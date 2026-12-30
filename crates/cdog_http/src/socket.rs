//! WebSocket connections: reqwest sends the HTTP request that asks for one
//! (so proxy, certificates and cookies work as for every request), then
//! tungstenite speaks the protocol on the upgraded connection.

use std::time::Duration;

use cdog_app::TransportError;
use cdog_app::ports::{SOCKET_BUFFER, SocketEvent, SocketIncoming, SocketOutgoing};
use cdog_domain::exchange::ResolvedRequest;
use futures_util::{SinkExt, StreamExt};
use reqwest::{StatusCode, Upgraded, header};
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout, timeout_at};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::handshake::client::generate_key;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, Role};
use tokio_tungstenite::tungstenite::{Error, Message};

use crate::transport_error;

/// The protocol version every server speaks (RFC 6455).
const VERSION: &str = "13";
/// How long the server may take to confirm closing.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);

type Socket = WebSocketStream<Upgraded>;

/// Asks for a connection and serves it in the background.
pub(crate) async fn connect(
    client: &reqwest::Client,
    request: ResolvedRequest,
    messages: SocketOutgoing,
) -> Result<SocketIncoming, TransportError> {
    let limit = request.transport.timeout;
    let socket = timeout(limit, open(client, request))
        .await
        .map_err(|_| TransportError::Timeout)??;
    let (events, incoming) = mpsc::channel(SOCKET_BUFFER);
    tokio::spawn(serve(socket, messages, events));
    Ok(incoming)
}

async fn open(
    client: &reqwest::Client,
    request: ResolvedRequest,
) -> Result<Socket, TransportError> {
    let key = generate_key();
    let mut url = request.url;
    let scheme = if url.scheme() == "wss" {
        "https"
    } else {
        "http"
    };
    url.set_scheme(scheme)
        .map_err(|()| TransportError::Other(format!("cannot connect to {url}")))?;
    let mut builder = client.get(url);
    for header in request.headers {
        builder = builder.header(header.name, header.value);
    }
    let response = builder
        .header(header::CONNECTION, "Upgrade")
        .header(header::UPGRADE, "websocket")
        .header(header::SEC_WEBSOCKET_VERSION, VERSION)
        .header(header::SEC_WEBSOCKET_KEY, &key)
        .send()
        .await
        .map_err(|error| transport_error(&error))?;
    if response.status() != StatusCode::SWITCHING_PROTOCOLS {
        return Err(TransportError::NoSocket(response.status().as_u16()));
    }
    let accepted = response.headers().get(header::SEC_WEBSOCKET_ACCEPT);
    if accepted.is_none_or(|accept| accept != derive_accept_key(key.as_bytes()).as_str()) {
        return Err(TransportError::Other(
            "the server's answer is no WebSocket handshake".into(),
        ));
    }
    let upgraded = response
        .upgrade()
        .await
        .map_err(|error| transport_error(&error))?;
    Ok(WebSocketStream::from_raw_socket(upgraded, Role::Client, None).await)
}

/// Passes messages in both directions until either side closes.
async fn serve(
    mut socket: Socket,
    mut messages: SocketOutgoing,
    events: mpsc::Sender<SocketEvent>,
) {
    let end = loop {
        tokio::select! {
            message = messages.recv() => {
                let Some(text) = message else {
                    break close(&mut socket, &events).await;
                };
                if let Err(error) = socket.send(Message::text(text)).await {
                    break failure(&error);
                }
            }
            received = socket.next() => match event_of(received) {
                None => {}
                Some(event @ (SocketEvent::Text(_) | SocketEvent::Binary(_))) => {
                    if events.send(event).await.is_err() {
                        return;
                    }
                }
                Some(end) => {
                    // Flushes the answer to the server's close frame.
                    let _ = timeout(CLOSE_TIMEOUT, socket.close(None)).await;
                    break end;
                }
            },
        }
    };
    // Nobody listening is fine: then nobody wants it.
    let _ = events.send(end).await;
}

/// Closes from this side; messages on their way still arrive.
async fn close(socket: &mut Socket, events: &mpsc::Sender<SocketEvent>) -> SocketEvent {
    let deadline = Instant::now() + CLOSE_TIMEOUT;
    let unconfirmed = SocketEvent::Closed {
        code: None,
        reason: String::new(),
    };
    if !matches!(timeout_at(deadline, socket.close(None)).await, Ok(Ok(()))) {
        return unconfirmed;
    }
    loop {
        match timeout_at(deadline, socket.next()).await {
            Err(_) => return unconfirmed,
            Ok(received) => match event_of(received) {
                None => {}
                Some(event @ (SocketEvent::Text(_) | SocketEvent::Binary(_))) => {
                    let _ = events.send(event).await;
                }
                Some(end) => return end,
            },
        }
    }
}

/// What was received, for the application; `None` for pings and pongs
/// (answered by tungstenite).
fn event_of(received: Option<Result<Message, Error>>) -> Option<SocketEvent> {
    Some(match received {
        Some(Ok(Message::Text(text))) => SocketEvent::Text(text.to_string()),
        Some(Ok(Message::Binary(bytes))) => SocketEvent::Binary(bytes.to_vec()),
        Some(Ok(Message::Close(frame))) => closed(frame),
        Some(Ok(_)) => return None,
        Some(Err(Error::ConnectionClosed)) | None => closed(None),
        Some(Err(error)) => failure(&error),
    })
}

fn closed(frame: Option<CloseFrame>) -> SocketEvent {
    let (code, reason) = frame.map_or((None, String::new()), |frame| {
        (Some(frame.code.into()), frame.reason.to_string())
    });
    SocketEvent::Closed { code, reason }
}

fn failure(error: &Error) -> SocketEvent {
    SocketEvent::Failed(TransportError::Other(error.to_string()))
}

#[cfg(test)]
#[path = "tests/socket.rs"]
mod tests;
