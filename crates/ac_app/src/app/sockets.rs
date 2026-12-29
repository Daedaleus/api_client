//! WebSocket connections: opened with a request's URL, headers and
//! authentication; each message is the request's body at that moment. What
//! happens on a connection is reported as `Socket…` events.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{MutexGuard, PoisonError};

use ac_domain::environment::interpolate;
use ac_domain::exchange::RequestBody;
use tokio::sync::mpsc;

use super::environments::Context;
use super::runs::{scope, secrets_of};
use super::secrets::explain;
use super::{App, Inner};
use crate::command::{CommandAck, SocketId};
use crate::error::AppError;
use crate::event::AppEvent;
use crate::history::Masking;
use crate::oauth::authorize;
use crate::ports::{BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretVault};
use crate::ports::{HistoryStore, ScriptAssist, SettingsStore};
use crate::ports::{SocketEvent, SocketIncoming, SocketOutgoing};
use crate::resolve::Prepared;
use crate::resolve_body::resolve_body;
use crate::signing::{Signer, aws, unix_now};
use crate::text::UserText;
use crate::view::{OutgoingRequest, SocketMessageView, VariableDraft};

/// Open connections; dropping a sender closes its connection.
pub(super) type Sockets = HashMap<SocketId, mpsc::UnboundedSender<String>>;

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
        self.inner.sockets().insert(socket_id, sender);
        let app = self.clone();
        self.inner.runtime.spawn(async move {
            let inner = &app.inner;
            let end = match inner.connect(prepared, messages).await {
                Ok(incoming) => {
                    // Nobody listening is fine: then nobody wants it.
                    let _ = inner.events.send(AppEvent::SocketOpened { socket_id });
                    inner.forward(socket_id, incoming).await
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
        let message = SocketMessageView::text(&masking.text(&text), true);
        self.inner
            .sockets()
            .get(&socket_id)
            .and_then(|sender| sender.send(text).ok())
            .ok_or(AppError::SocketNotOpen)?;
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
        let own = VariableDraft::to_plain_variables(&outgoing.variables);
        let runtime = self.runtime_variables(outgoing);
        let variables = scope(context.as_ref(), &own, &runtime).values();
        let unlocked = context
            .as_ref()
            .and_then(|context| context.unlocked.as_ref());
        let body = resolve_body(
            &outgoing.body.to_body(),
            &mut Vec::new(),
            context.as_ref().map(Context::root),
            &|text: &str| interpolate(text, |name| variables.get(name).copied()),
        )
        .map_err(|error| explain(error, unlocked))?;
        let Some(RequestBody::Bytes(bytes)) = body else {
            return Err(AppError::SocketMessageKind);
        };
        Ok((
            String::from_utf8_lossy(&bytes).into_owned(),
            Masking::new(secrets_of(unlocked), None),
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
    ) -> Result<SocketIncoming, UserText> {
        let mut request = prepared.request;
        if let Some(client) = &prepared.oauth {
            let token = self
                .tokens
                .token(&self.http, &self.login, client, request.verify_tls)
                .await
                .map_err(|error| error.user_text())?;
            authorize(&mut request, &token);
        }
        if let Some(Signer::Aws(credentials)) = &prepared.signer {
            aws::sign(&mut request, credentials, unix_now());
        }
        self.http
            .connect(request, prepared.cookies, messages)
            .await
            .map_err(|error| error.user_text())
    }

    /// Reports every message until the connection ends; returns how it did.
    async fn forward(&self, socket_id: SocketId, mut incoming: SocketIncoming) -> AppEvent {
        let closed = |code, reason, error| AppEvent::SocketClosed {
            socket_id,
            code,
            reason,
            error,
        };
        while let Some(event) = incoming.recv().await {
            let message = match event {
                SocketEvent::Text(text) => SocketMessageView::text(&text, false),
                SocketEvent::Binary(bytes) => SocketMessageView::binary(&bytes),
                SocketEvent::Closed { code, reason } => return closed(code, reason, None),
                SocketEvent::Failed(error) => {
                    return closed(None, String::new(), Some(error.user_text()));
                }
            };
            let _ = self
                .events
                .send(AppEvent::SocketMessage { socket_id, message });
        }
        closed(None, String::new(), None)
    }
}

#[cfg(test)]
#[path = "../tests/app_sockets.rs"]
mod tests;
