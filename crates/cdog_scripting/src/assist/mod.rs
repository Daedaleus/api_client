//! Checking and completing scripts (ADR S2): the TypeScript language
//! service in a long-lived `QuickJS` runtime on a thread of its own.
//!
//! - this file: [`TsAssist`], the [`ScriptAssist`] adapter.
//! - `files`: the compiler and library declarations, and their archive.
//! - `syntax`: syntax errors from oxc while the service starts.
//! - `service.js`: the language service set-up and the functions called.
//!
//! The service starts with the first question (about a second: loading the
//! compiler and parsing the libraries), not with the app. Questions wait in
//! order; each gets an answer through a channel, so callers never block a
//! UI thread. Until the service is ready a check answers at once with
//! oxc's syntax errors, marked as partial so the editor asks again.

mod files;
mod syntax;

pub use files::{COMPILER, TypeScriptFiles, is_library};

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use cdog_app::ports::{
    AssistError, CompletionKind, ScriptAssist, ScriptCheck, ScriptCompletion, ScriptDiagnostic,
    ScriptKind, Severity,
};
use rquickjs::{Context, Function, Object, Runtime, Value};
use serde::Deserialize;
use tokio::sync::oneshot;

use crate::{API_DECLARATIONS, FLOW_DECLARATIONS};

/// The service set-up, see `service.js`.
const SERVICE: &str = include_str!("service.js");
/// Time for starting the service (loading the compiler, parsing libraries).
const START_LIMIT: Duration = Duration::from_secs(60);
/// Time for one check or completion.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);
/// The compiler recurses deeply; the default stack of `QuickJS` is 256 KiB.
const STACK_SIZE: usize = 8 * 1024 * 1024;
/// The service thread's own stack: room for the `QuickJS` stack and the Rust
/// frames below it (debug builds need more).
const THREAD_STACK_SIZE: usize = 4 * STACK_SIZE;

/// Where the service is (stored in `TsAssist::state`).
mod state {
    /// Not asked anything yet.
    pub const IDLE: u8 = 0;
    /// Loading the compiler and libraries.
    pub const STARTING: u8 = 1;
    /// Started (or failed to start): jobs get the service's answer.
    pub const DONE: u8 = 2;
}

/// Where the files come from, called once, on the service's thread.
type Loader = Box<dyn FnOnce() -> Result<TypeScriptFiles, String> + Send>;

/// [`ScriptAssist`] with the TypeScript language service.
#[derive(Debug)]
pub struct TsAssist {
    jobs: Mutex<mpsc::Sender<Job>>,
    /// See `state`; set to `DONE` by the service thread.
    state: Arc<AtomicU8>,
}

enum Job {
    /// Start the service, nothing else.
    Start,
    Check(
        ScriptKind,
        String,
        oneshot::Sender<Result<Vec<ScriptDiagnostic>, AssistError>>,
    ),
    Complete(
        ScriptKind,
        String,
        usize,
        oneshot::Sender<Result<Vec<ScriptCompletion>, AssistError>>,
    ),
}

impl TsAssist {
    /// A checker that loads its files with `load` when first asked.
    ///
    /// # Panics
    /// If the operating system cannot start the service thread.
    #[must_use]
    pub fn new(load: impl FnOnce() -> Result<TypeScriptFiles, String> + Send + 'static) -> Self {
        let (sender, receiver) = mpsc::channel();
        let load: Loader = Box::new(load);
        let state = Arc::new(AtomicU8::new(state::IDLE));
        let done = Arc::clone(&state);
        std::thread::Builder::new()
            .name("script-assist".into())
            .stack_size(THREAD_STACK_SIZE)
            .spawn(move || serve(&receiver, load, &done))
            .expect("the operating system can start a thread");
        Self {
            jobs: Mutex::new(sender),
            state,
        }
    }

    /// Whether the service has started (or failed to); until then checks
    /// answer with syntax errors only.
    #[must_use]
    pub fn is_started(&self) -> bool {
        self.state.load(Ordering::Acquire) == state::DONE
    }

    /// Starts the service in the background unless it is already starting.
    fn warm_up(&self) {
        if self
            .state
            .compare_exchange(
                state::IDLE,
                state::STARTING,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
        {
            self.send(Job::Start);
        }
    }

    fn send(&self, job: Job) {
        // A send only fails when the service thread ended; the job's channel
        // is dropped then and the caller gets an error from it.
        let _ = self
            .jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send(job);
    }
}

impl ScriptAssist for TsAssist {
    async fn check(&self, kind: ScriptKind, source: String) -> Result<ScriptCheck, AssistError> {
        if !self.is_started() {
            self.warm_up();
            return Ok(ScriptCheck::syntax_only(syntax::diagnostics(&source)));
        }
        let (answer, receiver) = oneshot::channel();
        self.send(Job::Check(kind, source, answer));
        let diagnostics = receiver.await.unwrap_or_else(|_| Err(stopped()))?;
        Ok(ScriptCheck::complete(diagnostics))
    }

    async fn complete(
        &self,
        kind: ScriptKind,
        source: String,
        offset: usize,
    ) -> Result<Vec<ScriptCompletion>, AssistError> {
        let (answer, receiver) = oneshot::channel();
        self.send(Job::Complete(kind, source, offset, answer));
        receiver.await.unwrap_or_else(|_| Err(stopped()))
    }
}

/// The file with the API of a kind of script (see `service.js`).
fn api_file(kind: ScriptKind) -> &'static str {
    match kind {
        ScriptKind::Request => "/api.d.ts",
        ScriptKind::Flow => "/flow-api.d.ts",
    }
}

fn stopped() -> AssistError {
    AssistError("the checker stopped".into())
}

/// The service thread: starts the service with the first job, then answers.
fn serve(jobs: &mpsc::Receiver<Job>, load: Loader, state: &AtomicU8) {
    let mut load = Some(load);
    let mut service: Option<Result<Service, AssistError>> = None;
    for job in jobs {
        let started = service.get_or_insert_with(|| {
            let load = load.take().expect("loaded only once");
            let started = Service::start(load);
            state.store(state::DONE, Ordering::Release);
            started
        });
        match (job, started) {
            (Job::Start, _) => {}
            (Job::Check(kind, source, answer), Ok(service)) => {
                let _ = answer.send(service.check(kind, &source));
            }
            (Job::Complete(kind, source, offset, answer), Ok(service)) => {
                let _ = answer.send(service.complete(kind, &source, offset));
            }
            (Job::Check(_, _, answer), Err(error)) => {
                let _ = answer.send(Err(error.clone()));
            }
            (Job::Complete(_, _, _, answer), Err(error)) => {
                let _ = answer.send(Err(error.clone()));
            }
        }
    }
}

/// The running language service.
struct Service {
    // Kept alive with the context.
    _runtime: Runtime,
    context: Context,
    deadline: Arc<Mutex<Instant>>,
}

#[derive(Deserialize)]
struct RawDiagnostic {
    from: usize,
    to: usize,
    severity: String,
    message: String,
}

#[derive(Deserialize)]
struct RawCompletion {
    label: String,
    kind: String,
}

impl Service {
    fn start(load: Loader) -> Result<Self, AssistError> {
        let files = load().map_err(AssistError)?;
        let failed = |error: rquickjs::Error| AssistError(format!("cannot start: {error}"));
        let runtime = Runtime::new().map_err(failed)?;
        runtime.set_max_stack_size(STACK_SIZE);
        let deadline = Arc::new(Mutex::new(Instant::now() + START_LIMIT));
        let limit = Arc::clone(&deadline);
        runtime.set_interrupt_handler(Some(Box::new(move || {
            Instant::now() > *limit.lock().unwrap_or_else(PoisonError::into_inner)
        })));
        let context = Context::full(&runtime).map_err(failed)?;
        context.with(|ctx| -> Result<(), AssistError> {
            let thrown = |error: rquickjs::Error| {
                let exception = ctx.catch();
                AssistError(format!("cannot start: {error} {exception:?}"))
            };
            ctx.eval::<Value, _>(files.compiler).map_err(thrown)?;
            let declarations = Object::new(ctx.clone()).map_err(thrown)?;
            for (kind, text) in [
                (ScriptKind::Request, API_DECLARATIONS),
                (ScriptKind::Flow, FLOW_DECLARATIONS),
            ] {
                declarations.set(api_file(kind), text).map_err(thrown)?;
            }
            for (name, text) in files.libraries {
                declarations.set(format!("/{name}"), text).map_err(thrown)?;
            }
            ctx.globals().set("__files", declarations).map_err(thrown)?;
            ctx.eval::<Value, _>(SERVICE).map_err(thrown)?;
            Ok(())
        })?;
        Ok(Self {
            _runtime: runtime,
            context,
            deadline,
        })
    }

    /// Calls `function` of `service.js` and parses its JSON answer.
    fn call<T: for<'de> Deserialize<'de>>(
        &self,
        function: &str,
        kind: ScriptKind,
        source: &str,
        offset: Option<usize>,
    ) -> Result<T, AssistError> {
        *self.deadline.lock().unwrap_or_else(PoisonError::into_inner) =
            Instant::now() + ANSWER_LIMIT;
        let text = self.context.with(|ctx| -> rquickjs::Result<String> {
            let call: Function = ctx.globals().get(function)?;
            let api = api_file(kind);
            match offset {
                Some(offset) => call.call((api, source, offset)),
                None => call.call((api, source)),
            }
        });
        let text = text.map_err(|error| AssistError(error.to_string()))?;
        serde_json::from_str(&text).map_err(|error| AssistError(error.to_string()))
    }

    fn check(&self, kind: ScriptKind, source: &str) -> Result<Vec<ScriptDiagnostic>, AssistError> {
        let raw: Vec<RawDiagnostic> = self.call("__check", kind, source, None)?;
        Ok(raw
            .into_iter()
            .map(|diagnostic| ScriptDiagnostic {
                from: diagnostic.from,
                to: diagnostic.to,
                severity: match diagnostic.severity.as_str() {
                    "error" => Severity::Error,
                    "warning" => Severity::Warning,
                    _ => Severity::Hint,
                },
                message: diagnostic.message,
            })
            .collect())
    }

    fn complete(
        &self,
        kind: ScriptKind,
        source: &str,
        offset: usize,
    ) -> Result<Vec<ScriptCompletion>, AssistError> {
        let raw: Vec<RawCompletion> = self.call("__complete", kind, source, Some(offset))?;
        Ok(raw
            .into_iter()
            .map(|completion| ScriptCompletion {
                label: completion.label,
                kind: match completion.kind.as_str() {
                    "function" => CompletionKind::Function,
                    "property" => CompletionKind::Property,
                    "variable" => CompletionKind::Variable,
                    "type" => CompletionKind::Type,
                    "keyword" => CompletionKind::Keyword,
                    _ => CompletionKind::Other,
                },
            })
            .collect())
    }
}

#[cfg(test)]
#[path = "../tests/assist.rs"]
mod tests;
