//! Test double for sending requests.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cdog_domain::cookie::UnixSeconds;
use cdog_domain::exchange::{Header, ResolvedRequest, Response};
use cdog_domain::protocol::StatusCode;

use super::lock;
use tokio::sync::mpsc;

use crate::ports::{GrpcMethod, HttpSender, SettingsError, SharedCookieJar, TransportError};
use crate::ports::{SOCKET_BUFFER, SocketEvent, SocketIncoming, SocketOutgoing};

/// The time the fake handles cookies at: 2026-01-01 00:00:00 UTC.
pub const FAKE_NOW: UnixSeconds = 1_767_225_600;

/// `Set-Cookie`, compared without case.
const SET_COOKIE: &str = "set-cookie";
use crate::settings::{ClientIdentity, NetworkSettings, ProxySetting};

/// An [`HttpSender`] that answers with queued replies and records what was
/// sent. Without a queued reply it fails with [`TransportError::Other`].
#[derive(Debug, Default)]
pub struct FakeHttpSender {
    replies: Mutex<VecDeque<Result<Response, TransportError>>>,
    sent: Mutex<Vec<ResolvedRequest>>,
    messages: Arc<Mutex<Vec<String>>>,
    grpc_methods: Mutex<Option<Result<Vec<GrpcMethod>, TransportError>>>,
    cookies_sent: Mutex<Vec<Option<String>>>,
    network: Mutex<Option<NetworkSettings>>,
    identities: Mutex<Vec<ClientIdentity>>,
}

impl FakeHttpSender {
    /// A sender without replies.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues the next reply.
    #[must_use]
    pub fn reply(self, reply: Result<Response, TransportError>) -> Self {
        lock(&self.replies).push_back(reply);
        self
    }

    /// What to answer when asked for gRPC methods.
    #[must_use]
    pub fn with_grpc_methods(self, methods: Result<Vec<GrpcMethod>, TransportError>) -> Self {
        *lock(&self.grpc_methods) = Some(methods);
        self
    }

    /// All requests sent so far.
    #[must_use]
    pub fn sent(&self) -> Vec<ResolvedRequest> {
        lock(&self.sent).clone()
    }

    /// All messages sent over `WebSocket`s so far.
    #[must_use]
    pub fn messages(&self) -> Vec<String> {
        lock(&self.messages).clone()
    }

    /// Per request sent: the `Cookie` header its jar gave (`None` without
    /// a jar or matching cookies).
    #[must_use]
    pub fn cookies_sent(&self) -> Vec<Option<String>> {
        lock(&self.cookies_sent).clone()
    }

    /// The client certificates applied last.
    #[must_use]
    pub fn identities(&self) -> Vec<ClientIdentity> {
        lock(&self.identities).clone()
    }

    /// The network settings applied last, if any.
    #[must_use]
    pub fn network(&self) -> Option<NetworkSettings> {
        lock(&self.network).clone()
    }
}

impl HttpSender for FakeHttpSender {
    /// Like the real sender, sends the jar's cookies and keeps the ones the
    /// reply sets (at [`FAKE_NOW`]; no redirects).
    fn send(
        &self,
        request: ResolvedRequest,
        cookies: Option<SharedCookieJar>,
    ) -> impl Future<Output = Result<Response, TransportError>> + Send {
        let header = cookies
            .as_ref()
            .and_then(|jar| lock(jar).header_for(&request.url, FAKE_NOW));
        lock(&self.cookies_sent).push(header);
        let url = request.url.clone();
        lock(&self.sent).push(request);
        let reply = lock(&self.replies)
            .pop_front()
            .unwrap_or_else(|| Err(TransportError::Other("no reply queued".into())));
        if let (Some(jar), Ok(response)) = (&cookies, &reply) {
            let mut jar = lock(jar);
            for header in &response.headers {
                if header.name.eq_ignore_ascii_case(SET_COOKIE) {
                    jar.store(&url, &header.value, FAKE_NOW);
                }
            }
        }
        std::future::ready(reply)
    }

    /// A server that sends every message back and closes with code 1000 once
    /// the messages end. Hosts starting with `refused` answer 403.
    fn connect(
        &self,
        request: ResolvedRequest,
        _cookies: Option<SharedCookieJar>,
        mut messages: SocketOutgoing,
    ) -> impl Future<Output = Result<SocketIncoming, TransportError>> + Send {
        let host = request.url.host_str().unwrap_or_default().to_owned();
        lock(&self.sent).push(request);
        if host.starts_with("refused") {
            return std::future::ready(Err(TransportError::NoSocket(403)));
        }
        let (events, incoming) = mpsc::channel(SOCKET_BUFFER);
        let sent = Arc::clone(&self.messages);
        tokio::spawn(async move {
            while let Some(text) = messages.recv().await {
                lock(&sent).push(text.clone());
                let event = match text.as_str() {
                    "break" => SocketEvent::Failed(TransportError::Other("reset".into())),
                    "bytes" => SocketEvent::Binary(vec![0, 1, 2]),
                    _ => SocketEvent::Text(text),
                };
                let _ = events.send(event).await;
            }
            let closed = SocketEvent::Closed {
                code: Some(1000),
                reason: "bye".into(),
            };
            let _ = events.send(closed).await;
        });
        std::future::ready(Ok(incoming))
    }

    /// Answers with [`FakeHttpSender::with_grpc_methods`]; the request counts
    /// as sent.
    fn grpc_methods(
        &self,
        request: ResolvedRequest,
    ) -> impl Future<Output = Result<Vec<GrpcMethod>, TransportError>> + Send {
        lock(&self.sent).push(request);
        let methods = lock(&self.grpc_methods).clone();
        std::future::ready(
            methods.unwrap_or_else(|| Err(TransportError::Other("no methods given".into()))),
        )
    }

    /// Refuses a manual proxy whose URL is not `http(s)://` or `socks5://`
    /// and a client certificate without file (like the real sender would),
    /// else remembers the settings.
    fn configure(
        &self,
        network: &NetworkSettings,
        identities: &[ClientIdentity],
    ) -> Result<(), SettingsError> {
        if let Some(identity) = identities
            .iter()
            .find(|identity| identity.certificate.as_os_str().is_empty())
        {
            return Err(SettingsError(format!(
                "no certificate file for {}",
                identity.host.as_str()
            )));
        }
        if let ProxySetting::Manual { url, .. } = &network.proxy
            && !["http://", "https://", "socks5://"]
                .iter()
                .any(|scheme| url.starts_with(scheme))
        {
            return Err(SettingsError(format!("invalid proxy URL {url}")));
        }
        *lock(&self.network) = Some(network.clone());
        *lock(&self.identities) = identities.to_vec();
        Ok(())
    }
}

/// A response with status, `Content-Type` and body; 7 ms elapsed.
///
/// # Panics
/// If `status` is not a three-digit code.
#[must_use]
pub fn response(status: u16, content_type: &str, body: &str) -> Response {
    Response {
        status: StatusCode::new(status).expect("three-digit status"),
        headers: vec![Header::new("Content-Type", content_type)],
        body: body.as_bytes().to_vec(),
        elapsed: Duration::from_millis(7),
    }
}
