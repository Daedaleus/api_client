//! Desktop app: composition root and thin Tauri adapter.
//!
//! Wires the adapters into [`cdog_app::App`], exposes four Tauri commands
//! (`execute`, `query`, `assist`, `import_url`, …) and forwards every [`AppEvent`] to the window as
//! [`AppEventMessage`]. No logic lives here – it belongs in `cdog_app`.
//!
//! The TypeScript side of this interface (`apps/desktop/src/lib/bindings.ts`)
//! is generated from these types by tauri-specta; `mise run lint` fails when
//! the committed file is out of date, `mise run bindings` regenerates it
//! (program `src/bin/bindings.rs`).
//!
//! Keep this crate free of unit tests: on Windows, test binaries that link
//! Tauri lack the application manifest and cannot start
//! (`STATUS_ENTRYPOINT_NOT_FOUND`). Logic belongs in `cdog_app` anyway.

#[cfg(feature = "bindings")]
use std::path::Path;

use cdog_app::about::{self, ManualLanguage, WebPage};
use cdog_app::view::{AssistRequest, AssistResult, GrpcMethodView, LoginView, OutgoingRequest};
use cdog_app::{App, AppEvent, Command, CommandAck, Ports, Query, QueryResult, UserText, text};
use cdog_http::{BrowserOpener, DEFAULT_TIMEOUT, LoopbackLogin, ReqwestSender, SystemBrowser};
use cdog_scripting::{QuickJsRunner, TsAssist, TypeScriptFiles};
use cdog_secrets::{AgeVault, KeyConfig};
use cdog_storage::{FileCookies, FileHistory, FileSettings, FileStore, app_folders};
use serde::Serialize;
#[cfg(feature = "bindings")]
use specta_typescript::Typescript;
use tauri::{AppHandle, Manager, State};
use tauri_specta::{Event, collect_commands, collect_events};
use tokio::sync::broadcast::{Receiver, error::RecvError};

type DesktopApp = App<
    ReqwestSender,
    FileStore,
    AgeVault,
    LoopbackLogin,
    QuickJsRunner,
    TsAssist,
    FileHistory,
    FileSettings,
>;

/// The TypeScript compiler and libraries for the script checker, packed by
/// `build.rs`; unpacked when the first script editor asks.
const TYPESCRIPT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/typescript.deflate"));

/// The translation file, for a message before the window exists.
const MESSAGES: &str = include_str!("../../../../locales/app.json");
/// Text: the folders of the former version cannot be taken over.
const FOLDERS_IN_USE: &str = "error.folders_in_use";

/// The user's own key for secrets, in the app's config folder (ADR S4).
const IDENTITY_FILE: &str = "identity.txt";
/// Another folder for the app's data (request history, cookies), e.g. for
/// tests that must not touch the user's.
const DATA_DIR_VARIABLE: &str = "CDOG_DATA_DIR";
/// Another folder for the app's settings, likewise.
const CONFIG_DIR_VARIABLE: &str = "CDOG_CONFIG_DIR";

/// Another address to look up the newest version, for tests that must not
/// ask GitHub.
const LATEST_RELEASE_VARIABLE: &str = "CDOG_LATEST_RELEASE";

/// Header of the generated bindings file.
#[cfg(feature = "bindings")]
const BINDINGS_HEADER: &str = "// Generated from the Rust types by tauri-specta - do not edit.\n\
     // Regenerate with `mise run bindings`; `mise run lint` fails when this file is stale.";

/// The committed bindings file, relative to this crate.
pub const BINDINGS_PATH: &str = "../src/lib/bindings.ts";

/// An [`AppEvent`] on its way to the window.
#[derive(Debug, Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct AppEventMessage(pub AppEvent);

/// Carries out a command from the UI.
#[tauri::command]
#[specta::specta]
// Tauri commands receive their arguments by value.
#[allow(clippy::needless_pass_by_value)]
fn execute(app: State<'_, DesktopApp>, command: Command) -> Result<CommandAck, UserText> {
    app.execute(command).map_err(|error| error.user_text())
}

/// Answers a query from the UI.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)]
fn query(app: State<'_, DesktopApp>, query: Query) -> Result<QueryResult, UserText> {
    app.query(query).map_err(|error| error.user_text())
}

/// Checks or completes a script for the editor. Async: the checker needs
/// about a second to start, which must not block the window.
#[tauri::command]
#[specta::specta]
async fn assist(
    app: State<'_, DesktopApp>,
    request: AssistRequest,
) -> Result<AssistResult, UserText> {
    app.assist(request).await.map_err(|error| error.user_text())
}

/// Imports a collection from a URL (downloads it first). Async: the
/// download must not block the window.
#[tauri::command]
#[specta::specta]
async fn import_url(
    app: State<'_, DesktopApp>,
    url: String,
    login: Option<LoginView>,
) -> Result<CommandAck, UserText> {
    app.import_from_url(&url, login.as_ref())
        .await
        .map_err(|error| error.user_text())
}

/// Compares an open collection with a URL (downloads it first).
#[tauri::command]
#[specta::specta]
async fn check_update_from_url(
    app: State<'_, DesktopApp>,
    collection_id: String,
    url: String,
    login: Option<LoginView>,
) -> Result<CommandAck, UserText> {
    app.check_update_from_url(&collection_id, &url, login.as_ref())
        .await
        .map_err(|error| error.user_text())
}

/// Lists the methods of the gRPC server a request is for. Async: asking the
/// server must not block the window.
#[tauri::command]
#[specta::specta]
async fn grpc_methods(
    app: State<'_, DesktopApp>,
    request: OutgoingRequest,
) -> Result<Vec<GrpcMethodView>, UserText> {
    app.grpc_methods(&request).await
}

/// This version of the app.
#[tauri::command]
#[specta::specta]
fn app_version() -> &'static str {
    about::VERSION
}

/// The newest version, if it is newer than this one. Async: asking must not
/// block the window.
#[tauri::command]
#[specta::specta]
async fn check_version(app: State<'_, DesktopApp>) -> Result<Option<String>, UserText> {
    let latest_release = about::latest_release_or(other_latest_release().as_deref());
    app.check_version(latest_release)
        .await
        .map_err(|error| error.user_text())
}

/// Opens one of the app's pages in the user's browser, the manual in
/// `language`.
#[tauri::command]
#[specta::specta]
fn open_page(page: WebPage, language: ManualLanguage) -> Result<(), UserText> {
    let url = match page {
        WebPage::LatestRelease => about::latest_release_or(other_latest_release().as_deref()),
        _ => page.url(language),
    };
    SystemBrowser
        .open(&url)
        .map_err(|error| UserText::new(text::keys::OPEN_PAGE).with("detail", error))
}

/// The address in [`LATEST_RELEASE_VARIABLE`].
fn other_latest_release() -> Option<String> {
    std::env::var(LATEST_RELEASE_VARIABLE).ok()
}

/// Commands and events of the app, the single source for both the Tauri
/// handlers and the TypeScript bindings.
fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            execute,
            query,
            assist,
            import_url,
            check_update_from_url,
            grpc_methods,
            app_version,
            check_version,
            open_page
        ])
        .events(collect_events![AppEventMessage])
}

/// Writes the TypeScript bindings to `path`.
///
/// # Errors
/// If the types cannot be expressed in TypeScript or the file cannot be
/// written.
#[cfg(feature = "bindings")]
pub fn export_bindings(path: &Path) -> Result<(), specta_typescript::Error> {
    specta_builder()
        // Run ids, milliseconds and byte counts stay far below 2^53.
        .dangerously_cast_bigints_to_number()
        .export(Typescript::default().header(BINDINGS_HEADER), path)
}

/// The app's folders get its current name before anything opens them (the web
/// view keeps files in one). Not with folders of a test: the user's are none
/// of its business then.
///
/// `false` if that is not possible: starting anyway would look as if
/// settings, key and open collections were lost.
fn folders_ready() -> bool {
    let isolated = [CONFIG_DIR_VARIABLE, DATA_DIR_VARIABLE]
        .iter()
        .any(|name| std::env::var_os(name).is_some());
    if isolated {
        return true;
    }
    let Err(error) = app_folders::adopt_legacy(&app_folders::bases()) else {
        return true;
    };
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("CDog")
        .set_description(format!("{}\n\n{error}", in_every_language(FOLDERS_IN_USE)))
        .show();
    false
}

/// The text `key` in all languages: the user's choice is not known yet.
fn in_every_language(key: &str) -> String {
    let texts: serde_json::Value = serde_json::from_str(MESSAGES).unwrap_or_default();
    let texts = texts[key].as_object().into_iter().flatten();
    let texts: Vec<&str> = texts.filter_map(|(_, text)| text.as_str()).collect();
    texts.join("\n\n")
}

/// Runs the desktop app until the window is closed.
///
/// # Panics
/// If the window system or the web view cannot be started.
pub fn run() {
    if !folders_ready() {
        return;
    }
    let builder = specta_builder();
    tauri::Builder::default()
        // Native folder picker for opening and creating collections.
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(builder.invoke_handler())
        .setup(move |tauri_app| {
            builder.mount_events(tauri_app);
            // Commands run on the main thread; the app spawns its work on
            // Tauri's Tokio runtime instead.
            let runtime = tauri::async_runtime::handle().inner().clone();
            let identity = tauri_app.path().app_config_dir()?.join(IDENTITY_FILE);
            let config = match std::env::var_os(CONFIG_DIR_VARIABLE) {
                Some(folder) => std::path::PathBuf::from(folder),
                None => tauri_app.path().app_config_dir()?,
            };
            let data = match std::env::var_os(DATA_DIR_VARIABLE) {
                Some(folder) => std::path::PathBuf::from(folder),
                None => tauri_app.path().app_data_dir()?,
            };
            let app = App::new(
                Ports {
                    http: ReqwestSender::new(DEFAULT_TIMEOUT)?,
                    store: FileStore::new(),
                    vault: AgeVault::new(KeyConfig::from_environment(identity)),
                    login: LoopbackLogin::new(),
                    scripts: QuickJsRunner::default(),
                    assist: TsAssist::new(|| TypeScriptFiles::from_archive(TYPESCRIPT)),
                    history: FileHistory::new(&data),
                    settings: FileSettings::new(&config),
                    cookies: Box::new(FileCookies::new(&data)),
                },
                runtime,
            );
            // Requests go out with the defaults then; the settings dialog
            // tells the user why.
            if let Err(error) = app.apply_saved_settings() {
                eprintln!("settings not applied: {error}");
            }
            tauri::async_runtime::spawn(forward_events(
                tauri_app.handle().clone(),
                app.subscribe(),
            ));
            tauri_app.manage(app);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start the desktop app")
        .run(|handle, event| {
            // Unsaved collections (imports) end with the app.
            if let tauri::RunEvent::Exit = event {
                for error in handle.state::<DesktopApp>().discard_unsaved() {
                    eprintln!("cannot delete an unsaved collection: {error}");
                }
            }
        });
}

/// Forwards application events to the window until the app shuts down.
async fn forward_events(handle: AppHandle, mut events: Receiver<AppEvent>) {
    loop {
        match events.recv().await {
            Ok(event) => {
                // The window may already be closing; nothing to do then.
                let _ = AppEventMessage(event).emit(&handle);
            }
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => break,
        }
    }
}
