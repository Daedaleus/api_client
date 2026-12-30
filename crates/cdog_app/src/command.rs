//! Commands and queries from the UI and their answers.
//!
//! JSON shape (shared with the TypeScript UI, generated into `bindings.ts`):
//! `{"type": "sendRequest", "method": "GET", "url": "…"}` →
//! `{"type": "runStarted", "runId": 1}`. Ids are UUIDs as text, paths are
//! text in the platform's notation.

use serde::{Deserialize, Serialize};

use crate::ports::UserKey;
use crate::text::UserText;

use crate::view::SignalRMessageView;
use crate::view::SocketMessageView;
use crate::view::{
    AuthDraft, CertificateCheckView, CollectionRunSettings, CollectionView, ComparisonSettings,
    CookieKeyView, CookieView, EnvironmentDraft, ExampleView, ExpectedAccessView,
    ExpectedStatusView, ExportFormatView, HistoryItemView, KeyDraft, OutgoingRequest, ProjectView,
    RecipientsView, RequestDraft, RunOutcomeView, ScriptsDraft, SettingsView, SnippetLanguageView,
    TakenFieldView, TransportDraft, TryPlaceView, TrySettings, UpdateNoteView, VariableDraft,
    VariableUseView,
};

/// Something the user wants the application to do.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Command {
    /// Send a request; the result arrives as [`crate::AppEvent::RunFinished`].
    SendRequest {
        /// The request as entered.
        #[serde(flatten)]
        request: OutgoingRequest,
    },
    /// Open a WebSocket connection; what happens on it arrives as
    /// `Socket…` events ([`crate::AppEvent::SocketOpened`] and following).
    OpenSocket {
        /// The request with the URL (`ws` or `wss`), headers and
        /// authentication; its body is not sent yet.
        request: Box<OutgoingRequest>,
    },
    /// Send the body of a request as a text message.
    SendSocketMessage {
        /// The connection.
        socket_id: SocketId,
        /// The request as entered.
        request: Box<OutgoingRequest>,
    },
    /// Close a WebSocket connection.
    CloseSocket {
        /// The connection.
        socket_id: SocketId,
    },
    /// Open the collection in a folder.
    OpenCollection {
        /// The collection folder.
        path: String,
    },
    /// Create a new collection in a folder and open it.
    CreateCollection {
        /// The folder (created if needed).
        path: String,
        /// Display name.
        name: String,
    },
    /// Close an open collection (nothing is written).
    CloseCollection {
        /// The collection.
        collection_id: String,
    },
    /// Open the project in a folder (its collections are opened one by one).
    OpenProject {
        /// The folder with the project file.
        path: String,
    },
    /// Create an empty project in a folder.
    CreateProject {
        /// The folder (created if needed).
        path: String,
        /// Display name.
        name: String,
    },
    /// Give a project another name.
    RenameProject {
        /// The project's folder.
        path: String,
        /// New display name.
        name: String,
    },
    /// Add a collection to a project.
    AddToProject {
        /// The project's folder.
        path: String,
        /// The collection's folder.
        collection: String,
    },
    /// Take a collection out of a project; its files stay.
    RemoveFromProject {
        /// The project's folder.
        path: String,
        /// The collection's folder.
        collection: String,
    },
    /// Save a request edited in the editor.
    SaveRequest {
        /// The collection it belongs to.
        collection_id: String,
        /// The edited request (identified by its id).
        request: RequestDraft,
    },
    /// Create a new, empty request.
    CreateRequest {
        /// The collection.
        collection_id: String,
        /// The collection itself or a folder in it.
        parent_id: String,
        /// Display name.
        name: String,
    },
    /// Create a new folder.
    CreateFolder {
        /// The collection.
        collection_id: String,
        /// The collection itself or a folder in it.
        parent_id: String,
        /// Display name.
        name: String,
    },
    /// Copy a folder (with everything in it) or request as `name`, placed
    /// right after it; the copy gets new ids.
    DuplicateItem {
        /// The collection.
        collection_id: String,
        /// The folder or request.
        item_id: String,
        /// Name of the copy.
        name: String,
    },
    /// Move a folder or request into the collection or one of its folders,
    /// or to another place in the same folder.
    MoveItem {
        /// The collection.
        collection_id: String,
        /// The folder or request.
        item_id: String,
        /// The collection or folder it goes into.
        parent_id: String,
        /// Its position there among the other items (0 = first).
        index: usize,
    },
    /// Rename the collection, a folder or a request (files keep their names).
    RenameItem {
        /// The collection.
        collection_id: String,
        /// The collection itself, a folder or a request.
        item_id: String,
        /// New display name.
        name: String,
    },
    /// Move a folder, request or environment to the trash.
    DeleteItem {
        /// The collection.
        collection_id: String,
        /// The folder, request or environment.
        item_id: String,
    },
    /// Create a new, empty environment.
    CreateEnvironment {
        /// The collection.
        collection_id: String,
        /// Display name.
        name: String,
        /// The environment it belongs to, if any.
        #[serde(default)]
        parent_id: Option<String>,
    },
    /// Save an environment edited in the editor (name and variables).
    SaveEnvironment {
        /// The collection.
        collection_id: String,
        /// The edited environment (identified by its id).
        environment: EnvironmentDraft,
    },
    /// Save what the collection or one of its folders passes on to its
    /// requests: variables and authentication.
    SaveDefaults {
        /// The collection.
        collection_id: String,
        /// The collection itself or a folder in it.
        item_id: String,
        /// The variables in display order (no secrets).
        variables: Vec<VariableDraft>,
        /// The authentication (`inherit` on the collection means none).
        auth: AuthDraft,
        /// The certificate check (`inherit` on the collection means on).
        certificate_check: CertificateCheckView,
        /// Scripts around the requests in it.
        #[serde(default)]
        scripts: ScriptsDraft,
        /// Documentation in Markdown.
        #[serde(default)]
        docs: String,
        /// Redirects and time limit (`inherit` on the collection means the
        /// defaults).
        #[serde(default)]
        transport: TransportDraft,
    },
    /// Import another tool's collection as a new collection and open it:
    /// a Postman collection (v2.1, v2.0) or an `OpenAPI` 3 description (JSON
    /// or YAML), detected from the file.
    ImportCollection {
        /// The file to import.
        file: String,
        /// The folder for the new collection (created if needed); without
        /// one the collection stays unsaved until `SaveCollectionAs`.
        #[serde(default)]
        path: Option<String>,
    },
    /// Compare a collection with a newer version of what it was imported
    /// from (any format `ImportCollection` reads). Nothing is written yet.
    CheckUpdate {
        /// The collection.
        collection_id: String,
        /// The file with the newer version.
        file: String,
    },
    /// Carry out the update that was checked last. What the user changed
    /// stays, nothing is deleted.
    ApplyUpdate {
        /// The collection.
        collection_id: String,
        /// Fields to take from the source although the user changed them.
        taken: Vec<TakenFieldView>,
    },
    /// Write a collection in another tool's format to `file` (replacing
    /// it); what the format has no place for is listed.
    ExportCollection {
        /// The collection.
        collection_id: String,
        /// The format.
        format: ExportFormatView,
        /// The file to write.
        file: String,
        /// The environment whose variables go into the export (Playwright
        /// only); none if not given.
        #[serde(default)]
        environment_id: Option<String>,
    },
    /// Save an unsaved collection: move it to `path` (which must not exist
    /// or be an empty folder).
    SaveCollectionAs {
        /// The collection.
        collection_id: String,
        /// Where it goes.
        path: String,
    },
    /// Set who the collection's secrets are encrypted for and re-encrypt
    /// all secrets. Nothing changes if any of them cannot be decrypted.
    SetRecipients {
        /// The collection.
        collection_id: String,
        /// Public keys (`age1…`, `ssh-ed25519 …`, `ssh-rsa …`).
        recipients: Vec<String>,
    },
    /// Add a private key (age or SSH) to the user's keys.
    ImportKey {
        /// The key.
        key: KeyDraft,
    },
    /// Make an added age key the user's own one.
    UseKey {
        /// Its public key.
        public: String,
    },
    /// Remove an added key.
    RemoveKey {
        /// Its public key.
        public: String,
    },
    /// Forget the remembered login of the server the collection was imported
    /// from.
    ForgetSourceLogin {
        /// The collection.
        collection_id: String,
    },
    /// Add a cookie to a jar, or replace `original` with it.
    SaveCookie {
        /// The collection; `null` for requests outside a collection.
        #[serde(default)]
        collection_id: Option<String>,
        /// The cookie being edited; `null` to add one.
        #[serde(default)]
        original: Option<CookieKeyView>,
        /// The cookie.
        cookie: CookieView,
    },
    /// Remove one cookie from a jar.
    DeleteCookie {
        /// The collection; `null` for requests outside a collection.
        #[serde(default)]
        collection_id: Option<String>,
        /// The cookie.
        cookie: CookieKeyView,
    },
    /// Remove all cookies of a jar.
    ClearCookies {
        /// The collection; `null` for requests outside a collection.
        #[serde(default)]
        collection_id: Option<String>,
    },
    /// Write the body of a run's response, byte for byte, to `file`
    /// (replacing it). Kept for the last runs only.
    SaveResponseBody {
        /// The run.
        run_id: RunId,
        /// The file to write.
        file: String,
    },
    /// Keep the response of a run as an example of a saved request.
    SaveExample {
        /// The collection.
        collection_id: String,
        /// The request.
        request_id: String,
        /// The run whose response is kept.
        run_id: RunId,
        /// The example's name.
        name: String,
    },
    /// Remove an example of a saved request.
    DeleteExample {
        /// The collection.
        collection_id: String,
        /// The request.
        request_id: String,
        /// Its position in the list.
        index: usize,
    },
    /// Run the requests of a collection or folder one after another; each
    /// result arrives as [`crate::AppEvent::CollectionRunProgress`], the end
    /// as [`crate::AppEvent::CollectionRunFinished`].
    StartCollectionRun {
        /// The collection.
        collection_id: String,
        /// What to run, and how.
        settings: CollectionRunSettings,
    },
    /// Run flows one after another; each result arrives as
    /// [`crate::AppEvent::FlowFinished`], the end as
    /// [`crate::AppEvent::CollectionRunFinished`].
    StartFlowRun {
        /// The collection.
        collection_id: String,
        /// The chosen environment, if any.
        #[serde(default)]
        environment_id: Option<String>,
        /// Only the flow of this name; all if `null`.
        #[serde(default)]
        name: Option<String>,
    },
    /// Create a flow; the answer's created id is its name.
    CreateFlow {
        /// The collection.
        collection_id: String,
        /// The wanted name; the file name follows from it.
        name: String,
        /// TypeScript.
        source: String,
    },
    /// Save a flow edited in the editor.
    SaveFlow {
        /// The collection.
        collection_id: String,
        /// The flow.
        name: String,
        /// TypeScript.
        source: String,
    },
    /// Move a flow to the trash.
    DeleteFlow {
        /// The collection.
        collection_id: String,
        /// The flow.
        name: String,
    },
    /// Send requests with several environments, one role after the other;
    /// each result arrives as [`crate::AppEvent::ComparisonProgress`], the
    /// end as [`crate::AppEvent::CollectionRunFinished`].
    StartComparison {
        /// The collection.
        collection_id: String,
        /// What to send, and as whom.
        settings: ComparisonSettings,
    },
    /// Send a saved request once per value; each result arrives as
    /// [`crate::AppEvent::ValueTried`], the end as
    /// [`crate::AppEvent::CollectionRunFinished`].
    StartTries {
        /// The collection.
        collection_id: String,
        /// What to try, and where.
        settings: TrySettings,
    },
    /// Record or forget the statuses expected per role; others stay.
    ExpectAccess {
        /// The collection.
        collection_id: String,
        /// The request or folder to send first with every role.
        #[serde(default)]
        before_id: Option<String>,
        /// What to expect.
        statuses: Vec<ExpectedStatusView>,
    },
    /// Stop a run of a collection or of flows after the request on its way.
    CancelCollectionRun {
        /// The run from [`CommandAck::CollectionRunStarted`].
        collection_run_id: CollectionRunId,
    },
    /// Remove every entry of the request history.
    ClearHistory,
    /// Apply and save the app's settings (checked first: nothing is saved
    /// if they cannot be applied).
    SaveSettings {
        /// The settings.
        settings: SettingsView,
    },
}

/// Identifies one sending of a request, so the UI can match the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(transparent)]
pub struct RunId(pub u64);

/// Identifies a WebSocket connection, so the UI can match its events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(transparent)]
pub struct SocketId(pub u64);

/// Identifies a run of a collection or folder, so the UI can match its
/// results (each request of it also gets a [`RunId`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(transparent)]
pub struct CollectionRunId(pub u64);

/// Immediate answer to a [`Command`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CommandAck {
    /// The request is on its way.
    RunStarted {
        /// Id of this run.
        run_id: RunId,
    },
    /// A WebSocket connection is being opened.
    SocketOpening {
        /// Id of the connection.
        socket_id: SocketId,
    },
    /// A message was handed to the connection.
    SocketMessageSent {
        /// The message as sent; secrets are masked.
        message: SocketMessageView,
    },
    /// A WebSocket connection is being closed.
    SocketClosing,
    /// A collection was opened or changed; here is its current tree.
    CollectionChanged {
        /// The collection as it is now on disk.
        collection: Box<CollectionView>,
        /// The item a create command made, if any.
        created_id: Option<String>,
    },
    /// A project was opened or changed.
    ProjectChanged {
        /// The project as it is now on disk.
        project: ProjectView,
    },
    /// A collection was imported and opened.
    CollectionImported {
        /// The new collection.
        collection: Box<CollectionView>,
        /// What could not be taken over, to show the user.
        skipped: Vec<UserText>,
    },
    /// A collection was updated from its source.
    CollectionUpdated {
        /// The collection as it is now on disk.
        collection: Box<CollectionView>,
    },
    /// A collection was compared with its source.
    UpdateChecked {
        /// What would change and what the user can decide; empty if the
        /// collection is up to date.
        notes: Vec<UpdateNoteView>,
    },
    /// The examples of a request changed.
    ExamplesChanged {
        /// All of them now.
        examples: Vec<ExampleView>,
    },
    /// A cookie jar changed.
    CookiesChanged {
        /// Its cookies now.
        cookies: Vec<CookieView>,
    },
    /// A response body was written to a file.
    ResponseSaved,
    /// A collection was exported.
    CollectionExported {
        /// What the format has no place for, to show the user.
        left_out: Vec<UserText>,
    },
    /// A collection was closed.
    CollectionClosed {
        /// The collection.
        collection_id: String,
    },
    /// A flow was saved.
    FlowSaved,
    /// A run of a collection, a folder or flows started.
    CollectionRunStarted {
        /// Id of this run.
        collection_run_id: CollectionRunId,
        /// How many requests it will send (or flows it will run) if nothing stops it.
        total: u32,
    },
    /// A run of a collection will stop (or has stopped already).
    CollectionRunCancelled,
    /// The request history was cleared.
    HistoryCleared,
    /// The app's settings were applied and saved.
    SettingsSaved,
    /// The statuses expected per role changed.
    AccessExpected {
        /// All of them now.
        access: ExpectedAccessView,
    },
    /// The user's keys changed.
    KeysChanged {
        /// All of them now.
        keys: Vec<UserKey>,
    },
}

/// Something the UI wants to read.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Query {
    /// The places of a saved request that can take a tried value.
    TryPlaces {
        /// The collection.
        collection_id: String,
        /// The request.
        request_id: String,
    },
    /// The statuses expected per role of a collection.
    ExpectedAccess {
        /// The collection.
        collection_id: String,
    },
    /// The user's keys for secrets.
    Keys,
    /// The current tree of an open collection, read anew from disk.
    Collection {
        /// The collection.
        collection_id: String,
    },
    /// A saved request for the editor.
    Request {
        /// The collection.
        collection_id: String,
        /// The request.
        request_id: String,
    },
    /// The cURL command for a request as entered (variables and inherited
    /// auth applied, as when sending).
    Curl {
        /// The request as entered.
        #[serde(flatten)]
        request: Box<OutgoingRequest>,
    },
    /// Code that sends a request as entered, in `language` (variables and
    /// inherited auth applied, as when sending).
    Snippet {
        /// The language.
        language: SnippetLanguageView,
        /// The request as entered.
        #[serde(flatten)]
        request: Box<OutgoingRequest>,
    },
    /// Where a collection was imported from.
    ImportSource {
        /// The collection.
        collection_id: String,
    },
    /// The request history, newest first.
    History,
    /// The app's settings.
    Settings,
    /// One entry of the request history, to open as a new tab.
    HistoryEntry {
        /// The entry.
        id: String,
    },
    /// A pasted cURL command as a new, unsaved request.
    ParseCurl {
        /// The command.
        text: String,
    },
    /// Reads captured messages of a `SignalR` hub or Blazor Server app.
    ReadSignalR {
        /// One or more, as hex, Base64 or JSON.
        text: String,
    },
    /// Who the collection's secrets are encrypted for, and the user's own
    /// public key (created on first use).
    Recipients {
        /// The collection.
        collection_id: String,
    },
    /// Which variables the requests of a collection expect from it or the
    /// chosen environment.
    VariableUses {
        /// The collection.
        collection_id: String,
    },
    /// The response examples of a saved request.
    Examples {
        /// The collection.
        collection_id: String,
        /// The request.
        request_id: String,
    },
    /// The source of a flow.
    Flow {
        /// The collection.
        collection_id: String,
        /// The flow.
        name: String,
    },
    /// The cookies of a jar that have not expired.
    Cookies {
        /// The collection; `null` for requests outside a collection.
        #[serde(default)]
        collection_id: Option<String>,
    },
}

/// Answer to a [`Query`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum QueryResult {
    /// The places that can take a tried value.
    TryPlaces {
        /// In the order of the editor.
        places: Vec<TryPlaceView>,
    },
    /// The statuses expected per role.
    ExpectedAccess {
        /// All of them.
        access: ExpectedAccessView,
    },
    /// The user's keys, the own one first.
    Keys {
        /// The keys, by their public ones.
        keys: Vec<UserKey>,
    },
    /// The collection tree.
    Collection {
        /// The collection.
        collection: CollectionView,
    },
    /// The request.
    Request {
        /// The request.
        request: RequestDraft,
    },
    /// The cURL command.
    Curl {
        /// For a POSIX shell, one option per line.
        command: String,
    },
    /// Code that sends the request.
    Snippet {
        /// The code.
        code: String,
    },
    /// Where a collection was imported from.
    ImportSource {
        /// The address; `None` for a file or if it is not known.
        url: Option<String>,
    },
    /// The app's settings.
    Settings {
        /// The settings.
        settings: SettingsView,
        /// Why the saved settings could not be applied at start, if so.
        problem: Option<UserText>,
    },
    /// The request history, newest first.
    History {
        /// The entries.
        entries: Vec<HistoryItemView>,
    },
    /// One entry of the history, to open as a new tab.
    HistoryEntry {
        /// Its request (not saved, no id).
        request: Box<RequestDraft>,
        /// Its response or error.
        outcome: Box<RunOutcomeView>,
    },
    /// The request a cURL command describes.
    ParsedCurl {
        /// The request (not saved, no id).
        request: RequestDraft,
        /// Options that were not taken over, as written.
        ignored: Vec<String>,
    },
    /// The messages of a `SignalR` hub.
    SignalRMessages {
        /// In the order they were sent.
        messages: Vec<SignalRMessageView>,
        /// Bytes at the end that are no whole message.
        unread_bytes: u64,
    },
    /// The recipients.
    Recipients {
        /// The recipients and the user's own key.
        recipients: RecipientsView,
    },
    /// The variables the requests expect.
    VariableUses {
        /// By name; variables that scripts set while running are left out.
        uses: Vec<VariableUseView>,
    },
    /// The source of a flow.
    Flow {
        /// TypeScript.
        source: String,
    },
    /// The cookies of a jar.
    Cookies {
        /// In the order they were first set.
        cookies: Vec<CookieView>,
    },
    /// The examples of a request.
    Examples {
        /// In order.
        examples: Vec<ExampleView>,
    },
}
