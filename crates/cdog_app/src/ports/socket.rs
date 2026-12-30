//! WebSocket connections as the application sees them: a message goes into
//! one channel, what the server does comes out of another.

use tokio::sync::mpsc;

use super::TransportError;

/// Messages kept for the application before the connection stops reading.
pub const SOCKET_BUFFER: usize = 64;

/// Text messages to send; the connection is closed when the sender is
/// dropped.
pub type SocketOutgoing = mpsc::UnboundedReceiver<String>;

/// What the server sends, ending with [`SocketEvent::Closed`] or
/// [`SocketEvent::Failed`].
pub type SocketIncoming = mpsc::Receiver<SocketEvent>;

/// Something that happened on an open connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SocketEvent {
    /// A text message.
    Text(String),
    /// A binary message.
    Binary(Vec<u8>),
    /// The connection was closed in order, by either side.
    Closed {
        /// The close code, if one was given (RFC 6455, 7.4).
        code: Option<u16>,
        /// The reason given; may be empty.
        reason: String,
    },
    /// The connection broke.
    Failed(TransportError),
}
