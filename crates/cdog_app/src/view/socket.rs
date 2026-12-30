//! Messages of a WebSocket connection as the UI lists them.

use serde::Serialize;

/// Characters of a message that are shown; longer ones are cut.
const SHOWN_CHARS: usize = 100_000;

/// One message, sent or received.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SocketMessageView {
    /// Sent by the user, not the server.
    pub sent: bool,
    /// The text, perhaps cut; empty for a binary message.
    pub text: String,
    /// The message is binary (only its size is shown).
    pub binary: bool,
    /// `text` is only the start of the message.
    pub truncated: bool,
    /// Size of the whole message in bytes.
    pub size_bytes: u64,
}

impl SocketMessageView {
    /// A text message.
    #[must_use]
    pub fn text(text: &str, sent: bool) -> Self {
        let end = text.char_indices().nth(SHOWN_CHARS).map(|(end, _)| end);
        Self {
            sent,
            text: text[..end.unwrap_or(text.len())].to_owned(),
            binary: false,
            truncated: end.is_some(),
            size_bytes: size(text.len()),
        }
    }

    /// A received binary message.
    #[must_use]
    pub fn binary(bytes: &[u8]) -> Self {
        Self {
            sent: false,
            text: String::new(),
            binary: true,
            truncated: false,
            size_bytes: size(bytes.len()),
        }
    }
}

fn size(bytes: usize) -> u64 {
    u64::try_from(bytes).unwrap_or(u64::MAX)
}

#[cfg(test)]
#[path = "../tests/view_socket.rs"]
mod tests;
