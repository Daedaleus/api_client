//! Messages of the `SignalR` hub protocol, as captured by a proxy or the
//! developer tools of a browser, in a readable form. Blazor Server apps talk
//! this protocol (in its binary form, there called `blazorpack`); their
//! calls and what they change on the page are taken apart as well.
//!
//! - `encoding`: the bytes of a pasted text (hex, Base64).
//! - `hub`: bytes or JSON text as messages, all in the shape of the JSON
//!   protocol.
//! - `blazor`: names for the arguments of Blazor's calls.
//! - `render_batch`: the changes to the page Blazor sends.
//!
//! Protocol: <https://github.com/dotnet/aspnetcore/blob/main/src/SignalR/docs/specs/HubProtocol.md>

mod blazor;
mod encoding;
mod hub;
mod render_batch;

use serde_json::Value;

pub use hub::MessageKind;

/// Why a text could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SignalRError {
    /// It is neither hex nor Base64 nor JSON.
    #[error("neither hex nor Base64 nor JSON")]
    Encoding,
    /// The bytes are no messages of the hub protocol.
    #[error("no SignalR messages")]
    NoMessages,
}

/// One message.
#[derive(Debug, Clone, PartialEq)]
pub struct HubMessage {
    /// What it is.
    pub kind: MessageKind,
    /// The method it calls, if it calls one.
    pub target: Option<String>,
    /// What a call of Blazor is about: the event, method or script function.
    pub about: Option<String>,
    /// Everything it says, in the shape of the JSON protocol; what is known
    /// of Blazor's calls is taken apart.
    pub content: Value,
}

/// The messages of a text.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    /// In the order they were sent.
    pub messages: Vec<HubMessage>,
    /// Bytes at the end that are no whole message (cut off while copying).
    pub unread_bytes: usize,
}

/// Reads one or more messages in hex, Base64 or JSON.
///
/// # Errors
/// If the text is in none of these forms or has no message in it.
pub fn decode(text: &str) -> Result<Decoded, SignalRError> {
    if text.trim_start().starts_with('{') {
        return hub::from_text(text);
    }
    let candidates = encoding::bytes_of(text);
    if candidates.is_empty() {
        return Err(SignalRError::Encoding);
    }
    // A text of hex digits may be meant as Base64: what makes sense counts.
    candidates
        .iter()
        .find_map(|bytes| hub::from_bytes(bytes).ok())
        .ok_or(SignalRError::NoMessages)
}

#[cfg(test)]
#[path = "../tests/signalr.rs"]
mod tests;
