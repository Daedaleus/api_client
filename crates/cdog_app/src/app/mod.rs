//! The facade every user interface talks to.
//!
//! - this file: [`App`], its adapters ([`Ports`]) and the dispatch of
//!   commands and queries.
//! - `runs`: sending requests in the background.
//! - `script_runs`: a run with the request's scripts; variables they set.
//! - `collections`: open collections and changes to them.
//! - `environments`: environments of open collections.
//! - `secrets`: secret variable values (decrypt for sending, encrypt on save).
//! - `item_secrets`: secrets of the collection, its folders and requests, and
//!   the login of its import source.
//! - `recipients`: who secrets are encrypted for, re-encrypting on change.
//! - `runner`: running a collection's requests one after another (CLI).
//! - `flow_host`: what a running flow can do with the app.
//! - `flow_files`: reading and writing flows for the editor.
//! - `flows`: running flows, tests that send several requests.
//! - `interchange`: import from files, exports, cURL.
//! - `import_url`: import from a URL, with a login if needed.
//! - `update`: updating a collection from a newer version of its source.
//! - `defaults`: what the collection and its folders pass on to requests.
//! - `arrange`: duplicating and moving requests and folders.
//! - `assist`: checking and completing scripts in the editor.
//! - `history`: recording sent requests; listing, opening, clearing them.
//! - `sockets`: WebSocket connections and their messages.
//! - `settings`: the app's own settings (network), applied to the sender.

mod access;
mod arrange;
mod assist;
mod collection_runs;
mod collections;
mod cookie_jars;
mod cookies;
mod defaults;
mod environments;
mod examples;
mod flow_files;
mod flow_host;
mod flows;
mod grpc;
mod history;
mod import_url;
mod interchange;
mod item_secrets;
mod keys;
mod projects;
mod recipients;
mod responses;
mod runner;
mod runs;
mod script_runs;
mod secrets;
mod settings;
mod sockets;
mod tries;
mod update;
mod version_check;

pub use access::AccessPlan;
use defaults::DefaultsDraft;
pub use flows::FlowPlan;
pub use runner::RunPlan;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use cdog_domain::collection::ItemId;
use tokio::runtime::Handle;
use tokio::sync::broadcast;

use crate::command::{Command, CommandAck, Query, QueryResult};
use crate::error::AppError;
use crate::event::AppEvent;
use crate::oauth::TokenCache;
use crate::ports::{BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretVault};
use crate::ports::{CookieStore, HistoryStore, ProjectChange, ScriptAssist, SettingsStore};
use crate::text::UserText;
use script_runs::RuntimeVariables;

/// Events kept for slow subscribers before they start missing some.
///
/// WebSocket servers may send many messages at once.
const EVENT_CAPACITY: usize = 1024;

/// The adapters the application works with.
pub struct Ports<H, S, V, B, R, A, Y, Z> {
    /// Sends HTTP requests.
    pub http: H,
    /// Reads and writes collections.
    pub store: S,
    /// Encrypts and decrypts secrets.
    pub vault: V,
    /// Signs in in the browser (OAuth 2 authorization code).
    pub login: B,
    /// Runs request scripts.
    pub scripts: R,
    /// Checks and completes scripts in the editor.
    pub assist: A,
    /// Keeps the request history.
    pub history: Y,
    /// Keeps the app's own settings.
    pub settings: Z,
    /// Keeps the cookies between two starts.
    pub cookies: Box<dyn CookieStore>,
}

/// The application: send [`Command`]s and [`Query`]s, receive
/// [`AppEvent`]s.
///
/// Cheap to clone; clones share state.
pub struct App<H, S, V, B, R, A, Y, Z> {
    #[expect(
        clippy::type_complexity,
        reason = "one type parameter per port, so tests can plug in doubles"
    )]
    inner: Arc<Inner<H, S, V, B, R, A, Y, Z>>,
}

struct Inner<H, S, V, B, R, A, Y, Z> {
    http: H,
    store: S,
    vault: V,
    login: B,
    scripts: R,
    assist: A,
    history: Y,
    settings: Z,
    cookies: Box<dyn CookieStore>,
    /// Variables set by scripts, in memory only.
    runtime_variables: Mutex<RuntimeVariables>,
    /// Background work runs here, whichever thread calls `execute` – UIs
    /// may call from threads without a runtime (Tauri: the main thread).
    runtime: Handle,
    events: broadcast::Sender<AppEvent>,
    next_run: AtomicU64,
    /// OAuth 2 access tokens, in memory only.
    tokens: TokenCache,
    /// The bodies of the last responses (see `responses`).
    responses: Mutex<responses::KeptResponses>,
    /// Cookie jars per collection, never written into the collection.
    cookie_jars: cookie_jars::CookieJars,
    /// Open collections (id and folder) in the order they were opened. Their
    /// contents are read anew for every command, so changes made outside the
    /// app are picked up.
    open: Mutex<Vec<(ItemId, PathBuf)>>,
    /// Cancel flags of the collection runs on their way.
    collection_runs: Mutex<HashMap<crate::command::CollectionRunId, Arc<AtomicBool>>>,
    /// Open WebSocket connections.
    sockets: Mutex<sockets::Sockets>,
    /// Open collections that are not saved yet (in a temporary folder).
    temporary: Mutex<HashSet<ItemId>>,
    /// The update the user is looking at.
    pending_update: Mutex<Option<update::PendingUpdate>>,
    /// Why the saved settings could not be applied at start, if so.
    settings_problem: Mutex<Option<UserText>>,
}

impl<H, S, V, B, R, A, Y, Z> Clone for App<H, S, V, B, R, A, Y, Z> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<
    H: HttpSender,
    S: CollectionStore,
    V: SecretVault,
    B: BrowserLogin,
    R: ScriptRunner,
    A: ScriptAssist,
    Y: HistoryStore,
    Z: SettingsStore,
> App<H, S, V, B, R, A, Y, Z>
{
    /// Creates the application with its adapters; background work runs on
    /// `runtime`.
    #[must_use]
    pub fn new(ports: Ports<H, S, V, B, R, A, Y, Z>, runtime: Handle) -> Self {
        let (events, _) = broadcast::channel(EVENT_CAPACITY);
        Self {
            inner: Arc::new(Inner {
                http: ports.http,
                store: ports.store,
                vault: ports.vault,
                login: ports.login,
                scripts: ports.scripts,
                assist: ports.assist,
                history: ports.history,
                settings: ports.settings,
                cookies: ports.cookies,
                runtime_variables: Mutex::default(),
                runtime,
                events,
                next_run: AtomicU64::new(1),
                tokens: TokenCache::default(),
                cookie_jars: Mutex::default(),
                responses: Mutex::default(),
                collection_runs: Mutex::default(),
                sockets: Mutex::default(),
                open: Mutex::new(Vec::new()),
                temporary: Mutex::default(),
                pending_update: Mutex::default(),
                settings_problem: Mutex::default(),
            }),
        }
    }

    /// Receives all events from now on.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<AppEvent> {
        self.inner.events.subscribe()
    }

    /// Carries out a command. Long work continues in the background and
    /// reports through [`App::subscribe`]. May be called from any thread.
    ///
    /// # Errors
    /// [`AppError`] if the command cannot be carried out as given.
    pub fn execute(&self, command: Command) -> Result<CommandAck, AppError> {
        match command {
            Command::SendRequest { request } => self.send_request(&request),
            Command::OpenCollection { path } => self.open_collection(&path),
            Command::CreateCollection { path, name } => self.create_collection(&path, &name),
            Command::CloseCollection { collection_id } => self.close_collection(&collection_id),
            Command::SaveRequest {
                collection_id,
                request,
            } => self.save_request(&collection_id, &request),
            Command::CreateRequest {
                collection_id,
                parent_id,
                name,
            } => self.create_request(&collection_id, &parent_id, &name),
            Command::CreateFolder {
                collection_id,
                parent_id,
                name,
            } => self.create_folder(&collection_id, &parent_id, &name),
            Command::DuplicateItem {
                collection_id,
                item_id,
                name,
            } => self.duplicate_item(&collection_id, &item_id, &name),
            Command::MoveItem {
                collection_id,
                item_id,
                parent_id,
                index,
            } => self.move_item(&collection_id, &item_id, &parent_id, index),
            Command::RenameItem {
                collection_id,
                item_id,
                name,
            } => self.rename_item(&collection_id, &item_id, &name),
            Command::DeleteItem {
                collection_id,
                item_id,
            } => self.delete_item(&collection_id, &item_id),
            Command::CreateEnvironment {
                collection_id,
                name,
                parent_id,
            } => self.create_environment(&collection_id, &name, parent_id.as_deref()),
            Command::SaveEnvironment {
                collection_id,
                environment,
            } => self.save_environment(&collection_id, &environment),
            Command::SaveDefaults {
                collection_id,
                item_id,
                variables,
                auth,
                certificate_check,
                scripts,
                docs,
                transport,
            } => self.save_defaults(
                &collection_id,
                &item_id,
                &DefaultsDraft {
                    variables: &variables,
                    auth: &auth,
                    certificate_check,
                    scripts: &scripts,
                    docs: &docs,
                    transport,
                },
            ),
            other => self.execute_more(other),
        }
    }

    /// The commands around the collection tree: import and export,
    /// recipients, cookies, response bodies and examples, history and
    /// settings (split from [`App::execute`] to keep it readable).
    fn execute_more(&self, command: Command) -> Result<CommandAck, AppError> {
        match command {
            Command::ImportCollection { file, path } => {
                self.import_collection(&file, path.as_deref())
            }
            Command::CheckUpdate {
                collection_id,
                file,
            } => self.check_update_from_file(&collection_id, &file),
            Command::ApplyUpdate {
                collection_id,
                taken,
            } => self.apply_update(&collection_id, &taken),
            Command::ExportCollection {
                collection_id,
                format,
                file,
                environment_id,
            } => self.export_collection(&collection_id, format, &file, environment_id.as_deref()),
            Command::OpenProject { path } => self.open_project(&path),
            Command::CreateProject { path, name } => self.create_project(&path, &name),
            Command::RenameProject { path, name } => self.rename_project(&path, &name),
            Command::AddToProject { path, collection } => {
                self.change_project(&path, &ProjectChange::Add(collection.into()))
            }
            Command::RemoveFromProject { path, collection } => {
                self.change_project(&path, &ProjectChange::Remove(collection.into()))
            }
            Command::SaveCollectionAs {
                collection_id,
                path,
            } => self.save_collection_as(&collection_id, &path),
            Command::SetRecipients {
                collection_id,
                recipients,
            } => self.set_recipients(&collection_id, &recipients),
            Command::ImportKey { key } => self.import_key(&key),
            Command::UseKey { public } => self.use_key(&public),
            Command::RemoveKey { public } => self.remove_key(&public),
            Command::ForgetSourceLogin { collection_id } => {
                self.forget_source_login(&collection_id)
            }
            Command::SaveCookie {
                collection_id,
                original,
                cookie,
            } => self.save_cookie(collection_id.as_deref(), original.as_ref(), &cookie),
            Command::DeleteCookie {
                collection_id,
                cookie,
            } => self.delete_cookie(collection_id.as_deref(), &cookie),
            Command::ClearCookies { collection_id } => self.clear_cookies(collection_id.as_deref()),
            Command::SaveResponseBody { run_id, file } => self.save_response_body(run_id, &file),
            Command::SaveExample {
                collection_id,
                request_id,
                run_id,
                name,
            } => self.save_example(&collection_id, &request_id, run_id, &name),
            Command::DeleteExample {
                collection_id,
                request_id,
                index,
            } => self.delete_example(&collection_id, &request_id, index),
            Command::OpenSocket { request } => self.open_socket(&request),
            Command::SendSocketMessage { socket_id, request } => {
                self.send_socket_message(socket_id, &request)
            }
            Command::CloseSocket { socket_id } => Ok(self.close_socket(socket_id)),
            Command::ClearHistory => self.clear_history(),
            Command::SaveSettings { settings } => self.save_settings(&settings),
            other => self.execute_run(other),
        }
    }

    /// The commands around runs: of collections, roles and flows.
    fn execute_run(&self, command: Command) -> Result<CommandAck, AppError> {
        match command {
            Command::StartCollectionRun {
                collection_id,
                settings,
            } => self.start_collection_run(&collection_id, &settings),
            Command::StartFlowRun {
                collection_id,
                environment_id,
                name,
            } => self.start_flow_run(&collection_id, environment_id, name.as_deref()),
            Command::CreateFlow {
                collection_id,
                name,
                source,
            } => self.create_flow(&collection_id, &name, &source),
            Command::SaveFlow {
                collection_id,
                name,
                source,
            } => self.save_flow(&collection_id, &name, &source),
            Command::DeleteFlow {
                collection_id,
                name,
            } => self.delete_flow(&collection_id, &name),
            Command::CancelCollectionRun { collection_run_id } => {
                Ok(self.cancel_collection_run(collection_run_id))
            }
            Command::StartComparison {
                collection_id,
                settings,
            } => self.start_comparison(&collection_id, &settings),
            Command::StartTries {
                collection_id,
                settings,
            } => self.start_tries(&collection_id, &settings),
            Command::ExpectAccess {
                collection_id,
                before_id,
                statuses,
            } => self.expect_access(&collection_id, before_id.as_deref(), &statuses),
            earlier => unreachable!("handled by execute: {earlier:?}"),
        }
    }

    /// Answers a query. May be called from any thread.
    ///
    /// # Errors
    /// [`AppError`] if the collection or item is unknown or cannot be read.
    pub fn query(&self, query: Query) -> Result<QueryResult, AppError> {
        match query {
            Query::Collection { collection_id } => self.query_collection(&collection_id),
            Query::Request {
                collection_id,
                request_id,
            } => self.query_request(&collection_id, &request_id),
            Query::ExpectedAccess { collection_id } => self.query_expected_access(&collection_id),
            Query::TryPlaces {
                collection_id,
                request_id,
            } => self.query_try_places(&collection_id, &request_id),
            Query::Keys => self.query_keys(),
            Query::Recipients { collection_id } => self.query_recipients(&collection_id),
            Query::VariableUses { collection_id } => self.query_variable_uses(&collection_id),
            Query::Examples {
                collection_id,
                request_id,
            } => self.query_examples(&collection_id, &request_id),
            Query::Flow {
                collection_id,
                name,
            } => self.query_flow(&collection_id, &name),
            Query::Cookies { collection_id } => self.query_cookies(collection_id.as_deref()),
            Query::Curl { request } => self.query_curl(&request),
            Query::Snippet { language, request } => self.query_snippet(&request, language),
            Query::ParseCurl { text } => interchange::parse_curl(&text),
            Query::ReadSignalR { text } => interchange::read_signalr(&text),
            Query::History => self.query_history(),
            Query::ImportSource { collection_id } => self.query_import_source(&collection_id),
            Query::Settings => self.query_settings(),
            Query::HistoryEntry { id } => self.query_history_entry(&id),
        }
    }

    fn settings_problem(&self) -> MutexGuard<'_, Option<UserText>> {
        // Replaced whole; a panic leaves a usable value.
        self.inner
            .settings_problem
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn temporary(&self) -> MutexGuard<'_, HashSet<ItemId>> {
        // Ids are inserted or removed whole; a panic leaves the set usable.
        self.inner
            .temporary
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn open_collections(&self) -> MutexGuard<'_, Vec<(ItemId, PathBuf)>> {
        // A panic while holding the lock leaves the list consistent (it is
        // only ever pushed to or removed from).
        self.inner
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
