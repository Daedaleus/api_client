//! WebSocket connections: opened with a request's URL, headers and
//! authentication; each message is the request's body at that moment. What
//! happens on a connection is reported as `Socket…` events.
//!
//! `SignalR` hubs work the same way; what they need on top (asking how to
//! connect, the handshake, pings) is done here with `crate::hub`.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{MutexGuard, PoisonError};
use std::time::Duration;

use cdog_domain::exchange::{RequestBody, ResolvedRequest};
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout, timeout_at};

use super::environments::{Context, own_variables, secrets_of};
use super::runs::scope;
use super::secrets::explain;
use super::{App, Inner};
use crate::command::{CommandAck, SocketId};
use crate::error::AppError;
use crate::event::AppEvent;
use crate::history::Masking;
use crate::hub::{self, Negotiated, Records};
use crate::ports::{BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretVault};
use crate::ports::{HistoryStore, ScriptAssist, SettingsStore};
use crate::ports::{SharedCookieJar, TransportError};
use crate::ports::{SocketEvent, SocketIncoming, SocketOutgoing};
use crate::resolve::{Prepared, fill_in};
use crate::resolve_body::resolve_body;
use crate::signing::{Signer, aws, unix_now};
use crate::text::UserText;
use crate::view::{OutgoingRequest, SocketMessageView};

/// Hubs close a connection after 30 seconds without a message.
const PING_INTERVAL: Duration = Duration::from_secs(15);
/// How often a hub may refer to another address.
const MAX_REFERRALS: usize = 3;

/// Open connections.
pub(super) type Sockets = HashMap<SocketId, OpenSocket>;

/// An open connection; dropping it closes the connection.
pub(super) struct OpenSocket {
    sender: mpsc::UnboundedSender<String>,
    /// For a `SignalR` hub: the calls so far, which number them.
    calls: Option<u64>,
}

/// What keeps a connection to a `SignalR` hub going.
struct HubLink {
    /// Does not keep the connection open.
    sender: mpsc::WeakUnboundedSender<String>,
    records: Records,
    /// Records that came along with the answer to the handshake.
    early: Vec<String>,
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
    /// Checks the request at once and connects in the background.
    pub(super) fn open_socket(&self, outgoing: &OutgoingRequest) -> Result<CommandAck, AppError> {
        let prepared = self.prepare_socket(outgoing)?;
        if matches!(prepared.signer, Some(Signer::Digest { .. })) {
            return Err(AppError::SocketDigest);
        }
        let socket_id = SocketId(self.inner.next_run.fetch_add(1, Ordering::Relaxed));
        let (sender, messages) = mpsc::unbounded_channel();
        let link = hub::is_hub(&prepared.request.url).then(|| HubLink {
            sender: sender.downgrade(),
            records: Records::default(),
            early: Vec::new(),
        });
        let calls = link.is_some().then_some(0);
        let open = OpenSocket { sender, calls };
        self.inner.sockets().insert(socket_id, open);
        let app = self.clone();
        self.inner.runtime.spawn(async move {
            let inner = &app.inner;
            let end = match inner.connect(prepared, messages, link).await {
                Ok((incoming, link)) => {
                    // Nobody listening is fine: then nobody wants it.
                    let _ = inner.events.send(AppEvent::SocketOpened { socket_id });
                    inner.forward(socket_id, incoming, link).await
                }
                Err(error) => AppEvent::SocketClosed {
                    socket_id,
                    code: None,
                    reason: String::new(),
                    error: Some(error),
                },
            };
            inner.sockets().remove(&socket_id);
            let _ = inner.events.send(end);
        });
        Ok(CommandAck::SocketOpening { socket_id })
    }

    /// Sends the request's body as a message; answers with it as shown
    /// (secrets masked).
    pub(super) fn send_socket_message(
        &self,
        socket_id: SocketId,
        outgoing: &OutgoingRequest,
    ) -> Result<CommandAck, AppError> {
        let (text, masking) = self.socket_text(outgoing)?;
        let mut sockets = self.inner.sockets();
        let socket = sockets.get_mut(&socket_id).ok_or(AppError::SocketNotOpen)?;
        let (shown, sent) = match &mut socket.calls {
            None => (masking.text(&text), text),
            Some(calls) => {
                let record = hub::message(&text, *calls + 1).ok_or(AppError::HubMessage)?;
                *calls += 1;
                (masking.text(&record), hub::ended(&record))
            }
        };
        let message = SocketMessageView::text(&shown, true);
        socket
            .sender
            .send(sent)
            .map_err(|_| AppError::SocketNotOpen)?;
        Ok(CommandAck::SocketMessageSent { message })
    }

    /// Closes a connection; one that is closed already is fine.
    pub(super) fn close_socket(&self, socket_id: SocketId) -> CommandAck {
        self.inner.sockets().remove(&socket_id);
        CommandAck::SocketClosing
    }

    /// The body as text, with variables filled in, and what to mask in it.
    fn socket_text(&self, outgoing: &OutgoingRequest) -> Result<(String, Masking), AppError> {
        let context = self.context(outgoing.context.as_ref())?;
        let own = own_variables(context.as_ref(), &outgoing.variables);
        let runtime = self.runtime_variables(outgoing);
        let variables = scope(context.as_ref(), &own, &runtime).values();
        let body = resolve_body(
            &outgoing.body.to_body(),
            &mut Vec::new(),
            context.as_ref().map(Context::root),
            &|text: &str| fill_in(text, &variables),
        )
        .map_err(|error| explain(error, context.as_ref(), &own))?;
        let Some(RequestBody::Bytes(bytes)) = body else {
            return Err(AppError::SocketMessageKind);
        };
        Ok((
            String::from_utf8_lossy(&bytes).into_owned(),
            Masking::new(secrets_of(context.as_ref(), &own), None),
        ))
    }
}

impl<H: HttpSender, S, V, B: BrowserLogin, R, A, Y, Z> Inner<H, S, V, B, R, A, Y, Z> {
    fn sockets(&self) -> MutexGuard<'_, Sockets> {
        // Entries are inserted or removed whole; a panic leaves the map usable.
        self.sockets.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn connect(
        &self,
        prepared: Prepared,
        messages: SocketOutgoing,
        link: Option<HubLink>,
    ) -> Result<(SocketIncoming, Option<HubLink>), UserText> {
        let mut request = prepared.request;
        self.add_token(&mut request, prepared.oauth.as_ref())
            .await?;
        let signer = prepared.signer.as_ref();
        let cookies = prepared.cookies;
        let connected = if let Some(link) = link {
            self.connect_hub(request, signer, cookies, messages, link)
                .await
                .map(|(incoming, link)| (incoming, Some(link)))
        } else {
            let request = signed(request, signer);
            let incoming = self.http.connect(request, cookies, messages).await;
            incoming.map(|incoming| (incoming, None))
        };
        connected.map_err(|error| error.user_text())
    }

    /// Asks a `SignalR` hub how to connect, connects and agrees on the
    /// protocol.
    async fn connect_hub(
        &self,
        request: ResolvedRequest,
        signer: Option<&Signer>,
        cookies: Option<SharedCookieJar>,
        messages: SocketOutgoing,
        mut link: HubLink,
    ) -> Result<(SocketIncoming, HubLink), TransportError> {
        let limit = request.transport.timeout;
        let mut request = hub::over_http(request)?;
        let mut signer = signer;
        let mut referrals = 0;
        let token = loop {
            let ask = signed(hub::negotiation(&request), signer);
            let answer = self.http.send(ask, cookies.clone()).await?;
            match hub::negotiated(&answer)? {
                Negotiated::Connect(token) => break token,
                Negotiated::Elsewhere { url, token } if referrals < MAX_REFERRALS => {
                    referrals += 1;
                    signer = None;
                    request = hub::elsewhere(request, url, &token);
                }
                Negotiated::Elsewhere { .. } => {
                    return Err(TransportError::Hub("too many referrals".into()));
                }
            }
        };
        let socket = signed(hub::socket(request, &token)?, signer);
        let mut incoming = self.http.connect(socket, cookies, messages).await?;
        if let Some(sender) = link.sender.upgrade() {
            // Fails only if the connection has ended, which is noticed next.
            let _ = sender.send(hub::HANDSHAKE.to_owned());
        }
        let answer = timeout(limit, link.first_records(&mut incoming));
        let mut records = answer.await.map_err(|_| TransportError::Timeout)??;
        hub::accepted(&records.remove(0))?;
        link.early = records;
        Ok((incoming, link))
    }

    /// Reports every message until the connection ends; returns how it did.
    async fn forward(
        &self,
        socket_id: SocketId,
        mut incoming: SocketIncoming,
        mut link: Option<HubLink>,
    ) -> AppEvent {
        let closed = |code, reason, error| AppEvent::SocketClosed {
            socket_id,
            code,
            reason,
            error,
        };
        let report = |message| {
            // Nobody listening is fine: then nobody wants it.
            let _ = self
                .events
                .send(AppEvent::SocketMessage { socket_id, message });
        };
        let early = link.as_mut().map(|link| std::mem::take(&mut link.early));
        for record in early.into_iter().flatten().filter(|it| !hub::is_ping(it)) {
            report(SocketMessageView::text(&record, false));
        }
        let mut next_ping = Instant::now() + PING_INTERVAL;
        loop {
            let event = if let Some(link) = &link {
                let Ok(event) = timeout_at(next_ping, incoming.recv()).await else {
                    link.ping();
                    next_ping += PING_INTERVAL;
                    continue;
                };
                event
            } else {
                incoming.recv().await
            };
            let Some(event) = event else { break };
            match event {
                SocketEvent::Text(text) => match &mut link {
                    None => report(SocketMessageView::text(&text, false)),
                    Some(link) => {
                        let records = link.records.add(&text).into_iter();
                        for record in records.filter(|record| !hub::is_ping(record)) {
                            report(SocketMessageView::text(&record, false));
                        }
                    }
                },
                SocketEvent::Binary(bytes) => report(SocketMessageView::binary(&bytes)),
                SocketEvent::Closed { code, reason } => return closed(code, reason, None),
                SocketEvent::Failed(error) => {
                    return closed(None, String::new(), Some(error.user_text()));
                }
            }
        }
        closed(None, String::new(), None)
    }
}

impl HubLink {
    /// The first message of the hub: the answer to the handshake, perhaps
    /// with others behind it.
    async fn first_records(
        &mut self,
        incoming: &mut SocketIncoming,
    ) -> Result<Vec<String>, TransportError> {
        loop {
            match incoming.recv().await {
                Some(SocketEvent::Text(text)) => {
                    let records = self.records.add(&text);
                    if !records.is_empty() {
                        return Ok(records);
                    }
                }
                Some(SocketEvent::Failed(error)) => return Err(error),
                Some(SocketEvent::Closed { reason, .. }) if !reason.is_empty() => {
                    return Err(TransportError::Hub(reason));
                }
                Some(SocketEvent::Binary(_) | SocketEvent::Closed { .. }) | None => {
                    let why = "it did not answer the handshake";
                    return Err(TransportError::Hub(why.into()));
                }
            }
        }
    }

    fn ping(&self) {
        if let Some(sender) = self.sender.upgrade() {
            // Fails only if the connection has ended, which is noticed next.
            let _ = sender.send(hub::PING.to_owned());
        }
    }
}

/// `request` with an AWS signature, if that is its authentication.
fn signed(mut request: ResolvedRequest, signer: Option<&Signer>) -> ResolvedRequest {
    if let Some(Signer::Aws(credentials)) = signer {
        aws::sign(&mut request, credentials, unix_now());
    }
    request
}

#[cfg(test)]
#[path = "../tests/app_sockets.rs"]
mod tests;
