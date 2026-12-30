//! Messages of a `SignalR` hub as the UI lists them.

use cdog_interchange::signalr::{HubMessage, MessageKind};
use serde::Serialize;

/// What a message is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum SignalRKindView {
    /// Which encoding is used.
    Handshake,
    /// A method call.
    Invocation,
    /// An item of a stream.
    StreamItem,
    /// The result of a call.
    Completion,
    /// A call whose result is a stream.
    StreamInvocation,
    /// The caller wants no more items.
    CancelInvocation,
    /// Keeps the connection open.
    Ping,
    /// The connection ends.
    Close,
    /// Messages have arrived.
    Ack,
    /// The number of the next message.
    Sequence,
}

/// One message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SignalRMessageView {
    /// What it is.
    pub kind: SignalRKindView,
    /// The method it calls, if it calls one.
    pub target: Option<String>,
    /// The event, method or script function of a call of Blazor.
    pub about: Option<String>,
    /// Everything it says, as JSON.
    pub content: String,
}

impl From<HubMessage> for SignalRMessageView {
    fn from(message: HubMessage) -> Self {
        Self {
            kind: message.kind.into(),
            target: message.target,
            about: message.about,
            content: format!("{:#}", message.content),
        }
    }
}

impl From<MessageKind> for SignalRKindView {
    fn from(kind: MessageKind) -> Self {
        match kind {
            MessageKind::Handshake => Self::Handshake,
            MessageKind::Invocation => Self::Invocation,
            MessageKind::StreamItem => Self::StreamItem,
            MessageKind::Completion => Self::Completion,
            MessageKind::StreamInvocation => Self::StreamInvocation,
            MessageKind::CancelInvocation => Self::CancelInvocation,
            MessageKind::Ping => Self::Ping,
            MessageKind::Close => Self::Close,
            MessageKind::Ack => Self::Ack,
            MessageKind::Sequence => Self::Sequence,
        }
    }
}

#[cfg(test)]
#[path = "../tests/view_signalr.rs"]
mod tests;
