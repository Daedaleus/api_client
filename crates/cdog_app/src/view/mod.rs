//! View models: plain data for the UI, serialized as camelCase JSON.
//!
//! - [`auth`]: authentication of requests, folders and the collection.
//! - [`response`]: results of request runs.
//! - [`body`]: the body preview of a response.
//! - [`collection`]: the request tree and saved requests for editing.
//! - [`environment`]: environments and their variables.
//! - [`request_body`]: the body of a saved request.
//! - [`outgoing`]: a request as the editor sends it.
//! - [`project`]: collections that belong together.
//! - [`recipients`]: who secrets are encrypted for.
//! - [`run_report`]: results of running requests one after another.
//! - [`flow_report`]: results of running flows.
//! - [`collection_run`]: settings of a run started in the app.
//! - [`socket`]: messages of a WebSocket connection.
//! - [`update`]: what an update from the source will do.
//! - [`variable`]: variable rows and where variables come from when sending.

pub mod access;
pub mod assist;
pub mod auth;
pub mod body;
pub mod collection;
pub mod collection_run;
pub mod cookie;
pub mod environment;
pub mod example;
pub mod flow_report;
pub mod grpc;
pub mod history;
pub mod keys;
pub mod login;
pub mod outgoing;
pub mod params;
pub mod project;
pub mod recipients;
pub mod request_body;
pub mod response;
pub mod run_report;
pub mod schema_check;
pub mod scripts;
pub mod settings;
pub mod signalr;
pub mod snippet;
pub mod socket;
pub mod transport;
pub mod tries;
pub mod update;
pub mod variable;
mod xml;

pub use access::{
    AccessReport, AccessResult, ComparisonSettings, ExpectedAccessView, ExpectedStatusView,
};
pub use assist::{
    AssistRequest, AssistResult, CompletionKindView, CompletionView, DiagnosticView,
    ScriptKindView, SeverityView,
};
pub use auth::{AuthDraft, CertificateCheckView, KeyPlacementView, OAuth2GrantView};
pub use body::BodyView;
pub use collection::{CollectionView, HeaderDraft, RequestDraft, TreeItemView};
pub use collection_run::CollectionRunSettings;
pub use cookie::{CookieKeyView, CookieView};
pub use environment::{EnvironmentColorView, EnvironmentDraft};
pub use example::ExampleView;
pub use flow_report::{
    FlowReport, FlowRequestResult, FlowResult, FlowTestResult, FlowTimelineEntry, FlowTimelineEvent,
};
pub use grpc::GrpcMethodView;
pub use history::HistoryItemView;
pub use keys::{KeyDraft, KeyInput};
pub use login::LoginView;
pub use outgoing::OutgoingRequest;
pub use params::ParamDraft;
pub use project::ProjectView;
pub use recipients::RecipientsView;
pub use request_body::{BodyDraft, FormFieldDraft, MultipartFieldDraft};
pub use response::{HeaderView, ResponseView, RunOutcomeView, StatusClassView, TestResultView};
pub use run_report::{RunReport, RunResult, RunResultOutcome, RunStop};
pub(crate) use schema_check::{SchemaCheck, as_test as schema_test};
pub use schema_check::{SchemaCheckView, SchemaFindingView};
pub use scripts::ScriptsDraft;
pub use settings::{ClientCertificateView, ProxyView, SettingsView};
pub use signalr::{SignalRKindView, SignalRMessageView};
pub use snippet::{ExportFormatView, SnippetLanguageView};
pub use socket::SocketMessageView;
pub use transport::{CookiesView, RedirectsView, TransportDraft};
pub use tries::{MAX_TRIED_VALUES, TryPlace, TryPlaceView, TrySettings};
pub use update::{SourceFieldView, TakenFieldView, UpdateKindView, UpdateNoteView};
pub use variable::{SendContext, VariableDraft, VariableUseView};
