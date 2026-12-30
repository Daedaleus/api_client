//! Why a command or query cannot be carried out.

use cdog_domain::environment::UnresolvedVariable;
use cdog_domain::protocol::InvalidMethod;
use cdog_interchange::signalr::SignalRError;

use crate::ports::{AssistError, HistoryError, SecretError, SettingsError, StoreError};
use crate::text::{UserText, keys};

/// A command or query that cannot be carried out as given.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AppError {
    /// The method is not a valid HTTP token.
    #[error(transparent)]
    InvalidMethod(#[from] InvalidMethod),
    /// No URL entered.
    #[error("URL is empty")]
    EmptyUrl,
    /// The URL cannot be parsed.
    #[error("invalid URL: {0}")]
    InvalidUrl(String),
    /// The URL uses a scheme that does not work here.
    #[error("unsupported URL scheme {0:?}")]
    UnsupportedScheme(String),
    /// A header name is not a token or its value contains a line break.
    #[error("invalid header {0:?}")]
    InvalidHeader(String),
    /// A `{{name}}` without a value in the chosen environment (or none chosen).
    #[error(transparent)]
    UnresolvedVariable(#[from] UnresolvedVariable),
    /// A secret variable is used, but the secrets cannot be decrypted.
    #[error("secret {name:?} unavailable: {reason}")]
    SecretUnavailable {
        /// The variable.
        name: String,
        /// Why it cannot be decrypted.
        reason: SecretError,
    },
    /// Recipients not changed: secrets cannot be decrypted for
    /// re-encrypting.
    #[error("secrets of {environment:?} not re-encrypted: {reason}")]
    NotReencrypted {
        /// The environment they belong to; `None` for the collection itself.
        environment: Option<String>,
        /// Why they cannot be decrypted.
        reason: SecretError,
    },
    /// Encrypting or decrypting secrets failed.
    #[error(transparent)]
    Secret(#[from] SecretError),
    /// The OAuth 2 redirect URL is no `http` URL on the loopback address.
    #[error("redirect URL {0:?} is not on the loopback address")]
    RedirectNotLoopback(String),
    /// A relative file path in a request that belongs to no collection
    /// (relative paths are relative to the collection folder).
    #[error("relative file path {0:?} without a collection")]
    RelativeFile(String),
    /// HTTP Digest needs a second request, which a WebSocket has not.
    #[error("HTTP Digest does not work for WebSocket connections")]
    SocketDigest,
    /// Digest and AWS signatures are made for HTTP requests.
    #[error("HTTP Digest and AWS Signature do not work for gRPC")]
    GrpcAuth,
    /// Only text can be sent as a WebSocket message.
    #[error("only text can be sent as a WebSocket message")]
    SocketMessageKind,
    /// A message to a `SignalR` hub that is none.
    #[error("not a message of the SignalR hub protocol")]
    HubMessage,
    /// The WebSocket connection is closed.
    #[error("the WebSocket connection is not open")]
    SocketNotOpen,
    /// The variables of a GraphQL query are no JSON object.
    #[error("GraphQL variables: {0}")]
    GraphQlVariables(String),
    /// A pasted text is no usable cURL command.
    #[error(transparent)]
    Curl(#[from] cdog_interchange::curl::CurlError),
    /// A pasted text has no `SignalR` messages in it.
    #[error("no SignalR messages: {0}")]
    SignalR(#[from] SignalRError),
    /// A file cannot be imported.
    #[error(transparent)]
    Import(#[from] cdog_interchange::ImportError),
    /// No environment of this name in the collection.
    #[error("no environment named {0:?}")]
    UnknownEnvironment(String),
    /// Something about environments that belong to others.
    #[error(transparent)]
    EnvironmentTree(#[from] EnvironmentTreeError),
    /// Nothing in the collection matches what should be run.
    #[error("no folder or request at {0:?}")]
    NothingToRun(String),
    /// No status is expected of any role that should be checked.
    #[error("no expected statuses to check")]
    NothingExpected,
    /// The request that should be sent first with every role is gone.
    #[error("the request to send first is gone")]
    AccessBeforeGone,
    /// No values to try, or more than [`crate::view::MAX_TRIED_VALUES`].
    #[error("no values to try, or too many")]
    ValuesToTry,
    /// The request does not have the place for tried values any more.
    #[error("the request does not have this place any more")]
    TryPlaceGone,
    /// The collection has no flow to run, or none of this name.
    #[error("no flow {0:?}")]
    NoFlow(Option<String>),
    /// A data file of a run cannot be read.
    #[error(transparent)]
    DataFile(#[from] cdog_interchange::data_file::DataFileError),
    /// A data file that is neither CSV nor JSON (by its extension).
    #[error("data file {0:?} is neither .csv nor .json")]
    DataFileFormat(String),
    /// The script checker cannot answer.
    #[error(transparent)]
    Assist(#[from] AssistError),
    /// The request history cannot be read or written.
    #[error(transparent)]
    History(#[from] HistoryError),
    /// The app's settings cannot be read, written or applied.
    #[error(transparent)]
    Settings(#[from] SettingsError),
    /// An import from a URL got nothing usable.
    #[error("download failed: {0}")]
    Download(String),
    /// An import from a URL needs a user name and password for this host
    /// (or others than those sent).
    #[error("{0} asks for a login")]
    LoginRequired(String),
    /// "Save as" for a collection that is saved already.
    #[error("collection is saved already")]
    AlreadySaved,
    /// There is no checked update to carry out (any more).
    #[error("no update was checked")]
    NoUpdate,
    /// The collection is not open.
    #[error("collection is not open")]
    UnknownCollection,
    /// No folder or request with this id (any more).
    #[error("no such item")]
    UnknownItem,
    /// New items go into the collection or a folder, not a request.
    #[error("not a folder")]
    NotAFolder,
    /// A folder cannot be moved into itself or one of its folders.
    #[error("cannot move a folder into itself")]
    MoveIntoItself,
    /// A name is empty.
    #[error("name is empty")]
    EmptyName,
    /// The response of a run is no longer kept.
    #[error("response no longer kept")]
    ResponseGone,
    /// An example needs a text body.
    #[error("the body is no text")]
    ExampleNotText,
    /// A cookie entered by hand is not usable.
    #[error(transparent)]
    Cookie(#[from] cdog_domain::cookie::CookieProblem),
    /// Reading or writing a collection failed.
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Why something cannot be done with environments that belong to others.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EnvironmentTreeError {
    /// Several environments have this name.
    #[error("several environments named {name:?}: {}", paths.join(", "))]
    Ambiguous {
        /// The name asked for.
        name: String,
        /// Their full names (`DEV/Customer`).
        paths: Vec<String>,
    },
    /// An environment would belong to itself, or to one that is gone.
    #[error("the environment cannot belong to this one")]
    Cycle,
    /// An environment that others belong to is not deleted.
    #[error("other environments belong to {0:?}")]
    InUse(String),
}

impl EnvironmentTreeError {
    fn user_text(&self) -> UserText {
        match self {
            Self::Ambiguous { name, paths } => UserText::new(keys::AMBIGUOUS_ENVIRONMENT)
                .with("name", name.clone())
                .with("paths", paths.join(", ")),
            Self::Cycle => UserText::new(keys::ENVIRONMENT_CYCLE),
            Self::InUse(name) => UserText::new(keys::ENVIRONMENT_IN_USE).with("name", name.clone()),
        }
    }
}

impl AppError {
    /// The text to show the user.
    #[must_use]
    pub fn user_text(&self) -> UserText {
        match self {
            Self::InvalidMethod(InvalidMethod(method)) => {
                UserText::new(keys::METHOD_INVALID).with("method", method.clone())
            }
            Self::EmptyUrl => UserText::new(keys::URL_EMPTY),
            Self::InvalidUrl(reason) => {
                UserText::new(keys::URL_INVALID).with("reason", reason.clone())
            }
            Self::UnsupportedScheme(scheme) => {
                UserText::new(keys::URL_SCHEME).with("scheme", scheme.clone())
            }
            Self::InvalidHeader(name) => {
                UserText::new(keys::HEADER_INVALID).with("name", name.clone())
            }
            Self::UnresolvedVariable(UnresolvedVariable(name)) => {
                UserText::new(keys::VARIABLE_UNKNOWN).with("name", name.clone())
            }
            Self::SecretUnavailable {
                name,
                reason: SecretError::NoKey,
            } => UserText::new(keys::SECRET_UNAVAILABLE).with("name", name.clone()),
            Self::NotReencrypted {
                environment,
                reason: SecretError::NoKey,
            } => match environment {
                Some(environment) => UserText::new(keys::SECRET_NOT_REENCRYPTED)
                    .with("environment", environment.clone()),
                None => UserText::new(keys::SECRET_COLLECTION_NOT_REENCRYPTED),
            },
            Self::SecretUnavailable { reason, .. }
            | Self::NotReencrypted { reason, .. }
            | Self::Secret(reason) => reason.user_text(),
            Self::Assist(error) => error.user_text(),
            Self::History(error) => error.user_text(),
            Self::Settings(error) => error.user_text(),
            Self::RedirectNotLoopback(url) => {
                UserText::new(keys::OAUTH_REDIRECT).with("url", url.clone())
            }
            Self::RelativeFile(path) => {
                UserText::new(keys::FILE_RELATIVE).with("path", path.clone())
            }
            Self::SocketDigest => UserText::new(keys::SOCKET_DIGEST),
            Self::GrpcAuth => UserText::new(keys::GRPC_AUTH),
            Self::SocketMessageKind => UserText::new(keys::SOCKET_MESSAGE_KIND),
            Self::HubMessage => {
                UserText::new(keys::HUB_MESSAGE).with("example", crate::hub::EXAMPLE)
            }
            Self::SocketNotOpen => UserText::new(keys::SOCKET_NOT_OPEN),
            Self::GraphQlVariables(detail) => {
                UserText::new(keys::GRAPHQL_VARIABLES).with("detail", detail.clone())
            }
            Self::SignalR(SignalRError::Encoding) => UserText::new(keys::SIGNALR_ENCODING),
            Self::SignalR(SignalRError::NoMessages) => UserText::new(keys::SIGNALR_NO_MESSAGES),
            Self::Curl(error) => {
                UserText::new(keys::CURL_INVALID).with("detail", error.to_string())
            }
            Self::Import(error) => {
                UserText::new(keys::IMPORT_INVALID).with("detail", error.to_string())
            }
            Self::UnknownEnvironment(name) => {
                UserText::new(keys::UNKNOWN_ENVIRONMENT).with("name", name.clone())
            }
            Self::EnvironmentTree(error) => error.user_text(),
            Self::NothingExpected => UserText::new(keys::NOTHING_EXPECTED),
            Self::AccessBeforeGone => UserText::new(keys::ACCESS_BEFORE_GONE),
            Self::ValuesToTry => UserText::new(keys::VALUES_TO_TRY)
                .with("max", crate::view::MAX_TRIED_VALUES.to_string()),
            Self::TryPlaceGone => UserText::new(keys::TRY_PLACE_GONE),
            Self::NothingToRun(path) => {
                UserText::new(keys::NOTHING_TO_RUN).with("path", path.clone())
            }
            Self::NoFlow(None) => UserText::new(keys::NO_FLOWS),
            Self::NoFlow(Some(name)) => UserText::new(keys::UNKNOWN_FLOW).with("name", name),
            Self::DataFile(error) => {
                UserText::new(keys::DATA_FILE_INVALID).with("detail", error.to_string())
            }
            Self::DataFileFormat(path) => {
                UserText::new(keys::DATA_FILE_FORMAT).with("path", path.clone())
            }
            Self::UnknownCollection => UserText::new(keys::UNKNOWN_COLLECTION),
            Self::AlreadySaved => UserText::new(keys::ALREADY_SAVED),
            Self::NoUpdate => UserText::new(keys::NO_UPDATE),
            Self::Download(detail) => {
                UserText::new(keys::IMPORT_DOWNLOAD).with("detail", detail.clone())
            }
            Self::LoginRequired(host) => {
                UserText::new(keys::IMPORT_LOGIN).with("host", host.clone())
            }
            Self::UnknownItem => UserText::new(keys::UNKNOWN_ITEM),
            Self::NotAFolder => UserText::new(keys::NOT_A_FOLDER),
            Self::MoveIntoItself => UserText::new(keys::MOVE_INTO_ITSELF),
            Self::EmptyName => UserText::new(keys::NAME_EMPTY),
            Self::ResponseGone => UserText::new(keys::RESPONSE_GONE),
            Self::ExampleNotText => UserText::new(keys::EXAMPLE_NOT_TEXT),
            Self::Cookie(problem) => cookie_text(*problem),
            Self::Store(error) => error.user_text(),
        }
    }
}

fn cookie_text(problem: cdog_domain::cookie::CookieProblem) -> UserText {
    use cdog_domain::cookie::CookieProblem;
    UserText::new(match problem {
        CookieProblem::Name => keys::COOKIE_NAME,
        CookieProblem::Value => keys::COOKIE_VALUE,
        CookieProblem::Domain => keys::COOKIE_DOMAIN,
        CookieProblem::Path => keys::COOKIE_PATH,
    })
}
