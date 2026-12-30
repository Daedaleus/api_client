// Contract types with the Rust side, generated into bindings.ts by
// tauri-specta (`mise run bindings`). The UI receives what Rust serialized
// (`_Serialize` variants) and sends what Rust deserializes (`_Deserialize`);
// both are re-exported here under shorter names.

import type {
  AppEvent_Serialize,
  CollectionView_Serialize,
  CommandAck_Serialize,
  CookieView_Serialize,
  ExampleView_Serialize,
  Command_Deserialize,
  EnvironmentDraft_Deserialize,
  EnvironmentDraft_Serialize,
  ExpectedAccessView_Serialize,
  ExpectedStatusView_Serialize,
  HistoryItemView_Serialize,
  QueryResult_Serialize,
  RequestDraft_Deserialize,
  RequestDraft_Serialize,
  ResponseView_Serialize,
  RunOutcomeView_Serialize,
  ScriptsDraft_Serialize,
  SettingsView_Serialize,
  ClientCertificateView_Serialize,
  CollectionRunSettings_Deserialize,
  RunResult_Serialize,
  FlowRequestResult_Serialize,
  FlowResult_Serialize,
  FlowTestResult_Serialize,
  FlowTimelineEntry_Serialize,
  TreeItemView_Serialize,
  UpdateNoteView_Serialize,
  UserText,
  VariableDraft_Serialize,
  SignalRMessageView_Serialize,
  SocketMessageView,
} from './bindings';

export type {
  AssistRequest,
  AssistResult,
  AuthDraft,
  BodyDraft,
  BodyView,
  CompletionView,
  DiagnosticView,
  EnvironmentColorView as EnvironmentColor,
  WebPage,
  CertificateCheckView,
  ExportFormatView as ExportFormat,
  FormFieldDraft,
  GrpcMethodView as GrpcMethod,
  ProjectView,
  LoginView as Login,
  MultipartFieldDraft,
  SendContext,
  SnippetLanguageView as SnippetLanguage,
  HeaderDraft,
  HeaderView,
  OutgoingRequest,
  ProxyView,
  RedirectsView,
  RunStop,
  ScriptKindView as ScriptKind,
  CookiesView,
  CookieKeyView,
  Query,
  RecipientsView,
  KeyInput,
  UserKey,
  StatusClassView as StatusClass,
  SchemaCheckView,
  SchemaFindingView,
  TestResultView,
  TransportDraft,
  TryPlace,
  TryPlaceView,
  UserText,
  VariableUseView,
} from './bindings';

export type SignalRMessage = SignalRMessageView_Serialize;
export type AppEvent = AppEvent_Serialize;
export type Command = Command_Deserialize;
export type CommandAck = CommandAck_Serialize;
export type CollectionView = CollectionView_Serialize;
export type CookieView = CookieView_Serialize;
export type ExampleView = ExampleView_Serialize;
export type TreeItemView = TreeItemView_Serialize;
/** The statuses recorded per role. */
export type ExpectedAccessView = ExpectedAccessView_Serialize;
export type ExpectedStatusView = ExpectedStatusView_Serialize;
/** An environment as the app reports it. */
export type EnvironmentDraft = EnvironmentDraft_Serialize;
/** An environment as the editor sends it back. */
export type EnvironmentDraftInput = EnvironmentDraft_Deserialize;
/** A variable as the app reports it (secret values always empty). */
export type VariableDraft = VariableDraft_Serialize;
export type QueryResult = QueryResult_Serialize;
/** A saved request as the editor receives it. */
export type RequestDraft = RequestDraft_Serialize;
/** A saved request as the editor sends it back. */
export type RequestDraftInput = RequestDraft_Deserialize;
export type ResponseView = ResponseView_Serialize;
export type RunOutcome = RunOutcomeView_Serialize;
export type ScriptsDraft = ScriptsDraft_Serialize;
export type HistoryItemView = HistoryItemView_Serialize;
export type SettingsView = SettingsView_Serialize;
export type ClientCertificateView = ClientCertificateView_Serialize;
/** One request's result in a collection run. */
export type RunResult = RunResult_Serialize;
/** The tests of one flow in a run. */
export type FlowResult = FlowResult_Serialize;
export type FlowTestResult = FlowTestResult_Serialize;
export type FlowTimelineEntry = FlowTimelineEntry_Serialize;
/** A request a flow sent. */
export type FlowRequestResult = FlowRequestResult_Serialize;
/** How a run of a collection or folder should go. */
export type CollectionRunSettings = CollectionRunSettings_Deserialize;

/** An entry of an update from the source. */
export type UpdateNote = UpdateNoteView_Serialize;

/** A message of a WebSocket connection. */
export type SocketMessage = SocketMessageView;

/** The error of an import from a URL whose server asks for a (different) login. */
export const LOGIN_REQUIRED = 'error.import_login';

/** The collection in a `collectionChanged` acknowledgement. */
export type ChangedCollection = { collection: CollectionView; createdId: string | null };

export function isUserText(value: unknown): value is UserText {
  return (
    typeof value === 'object' &&
    value !== null &&
    typeof (value as UserText).key === 'string' &&
    typeof (value as UserText).args === 'object'
  );
}
