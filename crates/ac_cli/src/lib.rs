//! Command line runner: runs the requests of a collection – all, a folder or
//! one request – with an environment and reports the results, for CI.
//!
//! ```text
//! api-client-cli run ./my-api --env Staging --only Auth --format junit > report.xml
//! api-client-cli run ./my-api --env Staging --data users.csv --delay 200 --bail
//! api-client-cli flows ./my-api --env Staging
//! ```
//!
//! Exit code 0 when every request passed, 1 when one failed (no response, or
//! a status of 400 or more unless `--allow-error-status`), 2 when the run
//! could not start (no collection, unknown environment …).
//!
//! - this file: the run – wiring the adapters, the exit code.
//! - `args`: the command line.
//! - `flows`: running flows (tests over several requests) and their reports.
//! - `report`: text, JSON and `JUnit` output.
//! - `texts`: translated texts from `locales/app.json` (language from
//!   `LC_ALL`, `LC_MESSAGES` or `LANG`).
//!
//! Secrets are decrypted with the user's key, or in CI with the key in
//! `API_CLIENT_IDENTITY` (ADR S4).

mod args;
mod flows;
mod report;
mod texts;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ac_app::view::CollectionView;
use ac_app::{App, Command, CommandAck, Ports, RunPlan};
use ac_http::{DEFAULT_TIMEOUT, LoopbackLogin, ReqwestSender};
use ac_scripting::QuickJsRunner;
use ac_secrets::{AgeVault, KeyConfig};
use ac_storage::FileStore;
use clap::Parser;

pub use args::{Args, FlowsArgs, Format, RunArgs};
pub use flows::run_flows;
pub use texts::Texts;

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Every request passed.
    Passed,
    /// At least one request failed.
    Failed,
    /// The run could not start.
    Error,
}

impl From<Outcome> for ExitCode {
    fn from(outcome: Outcome) -> Self {
        Self::from(match outcome {
            Outcome::Passed => 0,
            Outcome::Failed => 1,
            Outcome::Error => 2,
        })
    }
}

/// The program: parses `arguments` and runs.
pub fn main(arguments: impl IntoIterator<Item = std::ffi::OsString>) -> ExitCode {
    let texts = Texts::from_environment();
    let args = match Args::try_parse_from(arguments) {
        Ok(args) => args,
        Err(error) => {
            // Help and version are not errors.
            let _ = error.print();
            return if error.use_stderr() {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            };
        }
    };
    let keys = KeyConfig::from_environment(config_dir().join(IDENTITY_FILE));
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let outcome = match args.command {
        args::Command::Run(args) => run(&args, &texts, keys, &mut out, &mut err),
        args::Command::Flows(args) => run_flows(&args, &texts, keys, &mut out, &mut err),
    };
    outcome.into()
}

/// The user's key file name in the app's config folder (as the desktop app).
const IDENTITY_FILE: &str = "identity.txt";
/// The desktop app's identifier, which names its config folder.
const APP_ID: &str = "io.github.daedaleus.apiclient";

/// The app's config folder, where the desktop app keeps the user's key.
fn config_dir() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::home_dir().map(|home| home.join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|home| home.join(".config")))
    };
    base.unwrap_or_default().join(APP_ID)
}

/// The app as the command line wires it.
type CliApp = App<
    ReqwestSender,
    FileStore,
    AgeVault,
    LoopbackLogin,
    QuickJsRunner,
    ac_app::ports::NoAssist,
    ac_app::ports::NoHistory,
    ac_app::ports::DefaultSettings,
>;

/// An open collection, ready to run.
struct Session {
    app: CliApp,
    collection: Box<CollectionView>,
    /// Last: the app uses it until it is dropped.
    runtime: tokio::runtime::Runtime,
}

impl Session {
    /// Wires the adapters and opens the collection in `folder`; why that
    /// failed goes to `err`.
    fn open(folder: &Path, texts: &Texts, keys: KeyConfig, err: &mut impl Write) -> Option<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|error| writeln!(err, "{error}"))
            .ok()?;
        let http = ReqwestSender::new(DEFAULT_TIMEOUT)
            .map_err(|error| writeln!(err, "{error}"))
            .ok()?;
        let app = App::new(
            Ports {
                http,
                store: FileStore::new(),
                vault: AgeVault::new(keys),
                login: LoopbackLogin::new(),
                scripts: QuickJsRunner::default(),
                // No editor, nothing to check.
                assist: ac_app::ports::NoAssist,
                // Runs in CI are not the user's history.
                history: ac_app::ports::NoHistory,
                // The CLI takes no settings from the desktop app.
                settings: ac_app::ports::DefaultSettings,
                // Every run starts without cookies.
                cookies: Box::new(ac_app::ports::NoCookieStore),
            },
            runtime.handle().clone(),
        );
        let collection = match app.execute(Command::OpenCollection {
            path: folder.display().to_string(),
        }) {
            Ok(CommandAck::CollectionChanged { collection, .. }) => collection,
            Ok(_) => return None,
            Err(error) => {
                fail(&error, texts, err);
                return None;
            }
        };
        Some(Self {
            app,
            collection,
            runtime,
        })
    }
}

/// Reports why a run cannot start.
fn fail(error: &ac_app::AppError, texts: &Texts, err: &mut impl Write) -> Outcome {
    let _ = writeln!(err, "{}", texts.error(&error.user_text()));
    Outcome::Error
}

/// Runs a collection as `args` says and writes the report to `out`, errors
/// to `err`.
pub fn run(
    args: &RunArgs,
    texts: &Texts,
    keys: KeyConfig,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Outcome {
    let Some(Session {
        app,
        collection,
        runtime,
    }) = Session::open(&args.collection, texts, keys, err)
    else {
        return Outcome::Error;
    };
    let data = match &args.data {
        Some(file) => match app.read_data_file(file) {
            Ok(rows) => rows,
            Err(error) => return fail(&error, texts, err),
        },
        None => Vec::new(),
    };
    let plan = RunPlan {
        only_iteration: None,
        environment: args.env.clone(),
        only: args.only.clone(),
        only_item: None,
        iterations: args.iterations,
        data,
        delay: std::time::Duration::from_millis(args.delay),
        stop_on_failure: args.bail,
        allow_error_status: args.allow_error_status,
    };
    let report = match runtime.block_on(app.run(&collection.id, &plan)) {
        Ok(report) => report,
        Err(error) => return fail(&error, texts, err),
    };
    let error_status_fails = !args.allow_error_status;
    let written = match args.format {
        Format::Text => report::text(
            &report,
            &collection.name,
            args.env.as_deref(),
            error_status_fails,
            texts,
        ),
        Format::Json => report::json(&report, error_status_fails),
        Format::Junit => report::junit(&report, &collection.name, error_status_fails, texts),
    };
    let _ = out.write_all(written.as_bytes());
    if report.failed(error_status_fails) == 0 {
        Outcome::Passed
    } else {
        Outcome::Failed
    }
}

#[cfg(test)]
#[path = "tests/run.rs"]
mod tests;
