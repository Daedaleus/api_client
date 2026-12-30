//! Interfaces to the outside world. Adapter crates implement them; tests use
//! the doubles in `testing`.
//!
//! - [`http`]: sending requests ([`HttpSender`]).
//! - [`grpc`]: what a gRPC server offers, asked for by the [`HttpSender`].
//! - [`store`]: reading and writing collections ([`CollectionStore`]).
//! - [`secrets`]: encrypting secret values ([`SecretVault`]).
//! - [`login`]: signing in in the browser ([`BrowserLogin`]).
//! - [`script`]: running request scripts ([`ScriptRunner`]).
//! - [`flow`]: running flows, which send several requests ([`FlowHost`]).
//! - [`assist`]: checking and completing scripts ([`ScriptAssist`]).
//! - [`history`]: keeping the request history ([`HistoryStore`]).
//! - [`cookies`]: keeping the cookies between two starts ([`CookieStore`]).
//! - [`socket`]: WebSocket connections, opened by the [`HttpSender`].
//! - [`settings`]: keeping the app's own settings ([`SettingsStore`]).

pub mod assist;
pub mod cookies;
pub mod flow;
pub mod grpc;
pub mod history;
pub mod http;
pub mod login;
pub mod project;
pub mod script;
pub mod secrets;
pub mod settings;
pub mod socket;
pub mod store;

pub use assist::{
    AssistError, CompletionKind, NoAssist, ScriptAssist, ScriptCheck, ScriptCompletion,
    ScriptDiagnostic, ScriptKind, Severity,
};
pub use cdog_interchange::contract::Contract;
pub use cookies::{CookieStore, CookieStoreError, NoCookieStore};
pub use flow::{
    FlowEntry, FlowEvent, FlowHost, FlowJob, FlowOverrides, FlowReply, FlowRow, FlowSend, FlowTest,
};
pub use grpc::GrpcMethod;
pub use history::{HistoryError, HistoryStore, NoHistory};
pub use http::{HttpSender, SharedCookieJar, TransportError};
pub use login::{BrowserLogin, LoginError, PendingLogin};
pub use project::{OpenedProject, ProjectChange};
pub use script::{
    ScriptError, ScriptJob, ScriptOutcome, ScriptRequest, ScriptResponse, ScriptRunner, TestResult,
};
pub use secrets::{
    KeyOrigin, KeySource, SecretError, SecretValues, SecretVault, SecretsOf, UserKey,
};
pub use settings::{DefaultSettings, SettingsError, SettingsStore};
pub use socket::{SOCKET_BUFFER, SocketEvent, SocketIncoming, SocketOutgoing};
pub use store::{
    CollectionStore, FlowFile, Location, OpenedCollection, PROTOS_FOLDER, StoreError,
    StoreErrorKind, TextFile,
};
