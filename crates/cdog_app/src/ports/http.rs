//! Sending HTTP requests.

use std::future::Future;
use std::sync::{Arc, Mutex};

use cdog_domain::cookie::CookieJar;
use cdog_domain::exchange::{ResolvedRequest, Response};

use crate::ports::{GrpcMethod, SettingsError, SocketIncoming, SocketOutgoing};
use crate::settings::{ClientIdentity, NetworkSettings};
use crate::text::{UserText, keys};

/// The cookies of one collection, shared between the requests sent for it.
pub type SharedCookieJar = Arc<Mutex<CookieJar>>;

/// Sends HTTP requests.
pub trait HttpSender: Send + Sync + 'static {
    /// Sends the request and reads the whole response.
    ///
    /// A gRPC request ([`ResolvedRequest::is_grpc`]) has its message as JSON
    /// in the body; its response is JSON too, with the HTTP status that
    /// corresponds to the gRPC status (header `grpc-status`).
    ///
    /// With a `cookies` jar, its matching cookies are sent and the cookies
    /// the server sets are kept in it – also on every redirect followed. A
    /// `Cookie` header of the request itself replaces the jar's cookies.
    ///
    /// A response with an error status (4xx, 5xx) is a normal `Ok`; only
    /// failures to get a response at all are errors.
    fn send(
        &self,
        request: ResolvedRequest,
        cookies: Option<SharedCookieJar>,
    ) -> impl Future<Output = Result<Response, TransportError>> + Send;

    /// Opens a WebSocket connection with the URL (`ws` or `wss`) and headers
    /// of `request`; method and body do not matter, redirects are not
    /// followed. Cookies as in [`HttpSender::send`]. `messages` are sent
    /// from now on, and the connection is closed when their sender is gone.
    fn connect(
        &self,
        request: ResolvedRequest,
        cookies: Option<SharedCookieJar>,
        messages: SocketOutgoing,
    ) -> impl Future<Output = Result<SocketIncoming, TransportError>> + Send;

    /// Lists the methods that can be called at the URL (`grpc` or `grpcs`; a
    /// path does not matter) of `request`, by service: from its `.proto`
    /// files and from the server, asked with the request's headers.
    fn grpc_methods(
        &self,
        request: ResolvedRequest,
    ) -> impl Future<Output = Result<Vec<GrpcMethod>, TransportError>> + Send;

    /// Applies the app's network settings (proxy, extra CA certificates) and
    /// the client certificates (passphrases decrypted) to all later
    /// requests. Nothing changes if they cannot be applied.
    ///
    /// # Errors
    /// [`SettingsError`] if the proxy URL is invalid or a certificate or key
    /// file cannot be read, parsed or decrypted.
    fn configure(
        &self,
        network: &NetworkSettings,
        identities: &[ClientIdentity],
    ) -> Result<(), SettingsError>;
}

impl<T: HttpSender> HttpSender for Arc<T> {
    fn send(
        &self,
        request: ResolvedRequest,
        cookies: Option<SharedCookieJar>,
    ) -> impl Future<Output = Result<Response, TransportError>> + Send {
        T::send(self, request, cookies)
    }

    fn connect(
        &self,
        request: ResolvedRequest,
        cookies: Option<SharedCookieJar>,
        messages: SocketOutgoing,
    ) -> impl Future<Output = Result<SocketIncoming, TransportError>> + Send {
        T::connect(self, request, cookies, messages)
    }

    fn grpc_methods(
        &self,
        request: ResolvedRequest,
    ) -> impl Future<Output = Result<Vec<GrpcMethod>, TransportError>> + Send {
        T::grpc_methods(self, request)
    }

    fn configure(
        &self,
        network: &NetworkSettings,
        identities: &[ClientIdentity],
    ) -> Result<(), SettingsError> {
        T::configure(self, network, identities)
    }
}

/// Why no response arrived.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransportError {
    /// The server did not answer in time.
    #[error("timed out")]
    Timeout,
    /// No connection could be established (DNS, refused, TLS …).
    #[error("connection failed: {0}")]
    Connect(String),
    /// A file of the body cannot be read.
    #[error("cannot read {path}: {detail}")]
    File {
        /// The file.
        path: String,
        /// Why (from the operating system).
        detail: String,
    },
    /// The server answered a WebSocket request with an HTTP status instead
    /// of opening the connection.
    #[error("no WebSocket: the server answered {0}")]
    NoSocket(u16),
    /// A `SignalR` hub does not let us connect.
    #[error("no connection to the SignalR hub: {0}")]
    Hub(String),
    /// No schema (or no usable one) for the called gRPC method.
    #[error("no gRPC schema: {0}")]
    GrpcSchema(String),
    /// What came back is no gRPC over HTTP/2, e.g. from an HTTP server or
    /// from a proxy that cannot pass it on.
    #[error("no gRPC answer: {0}")]
    GrpcProtocol(String),
    /// The body does not fit the schema of the called gRPC method.
    #[error("not a valid gRPC message: {0}")]
    GrpcMessage(String),
    /// Any other failure while sending or receiving.
    #[error("request failed: {0}")]
    Other(String),
}

impl TransportError {
    /// The text to show the user.
    #[must_use]
    pub fn user_text(&self) -> UserText {
        match self {
            Self::Timeout => UserText::new(keys::TIMEOUT),
            Self::Connect(detail) => UserText::new(keys::CONNECT).with("detail", detail.clone()),
            Self::File { path, detail } => UserText::new(keys::FILE_UNREADABLE)
                .with("path", path.clone())
                .with("detail", detail.clone()),
            Self::NoSocket(status) => {
                UserText::new(keys::SOCKET_REFUSED).with("status", status.to_string())
            }
            Self::Hub(detail) => UserText::new(keys::HUB_REFUSED).with("detail", detail.clone()),
            Self::GrpcSchema(detail) => {
                UserText::new(keys::GRPC_SCHEMA).with("detail", detail.clone())
            }
            Self::GrpcProtocol(detail) => {
                UserText::new(keys::GRPC_PROTOCOL).with("detail", detail.clone())
            }
            Self::GrpcMessage(detail) => {
                UserText::new(keys::GRPC_MESSAGE).with("detail", detail.clone())
            }
            Self::Other(detail) => UserText::new(keys::REQUEST).with("detail", detail.clone()),
        }
    }
}
