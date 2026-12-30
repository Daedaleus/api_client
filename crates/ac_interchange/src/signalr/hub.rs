//! The two encodings of the hub protocol: JSON texts, each ended by a record
//! separator, and `MessagePack` arrays, each after its length. Both become
//! the objects of the JSON protocol.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};

use super::{Decoded, HubMessage, SignalRError, blazor};

/// Ends a JSON message, also the handshake of a binary connection.
const RECORD_SEPARATOR: u8 = 0x1e;
/// A length is a 32-bit number, seven bits per byte.
const MAX_LENGTH_BYTES: usize = 5;

/// What a message is; the numbers are those of the protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    /// The first message of either side: which encoding is used.
    Handshake,
    /// A method call (1).
    Invocation,
    /// An item of a stream (2).
    StreamItem,
    /// The result of a call or the end of a stream (3).
    Completion,
    /// A call whose result is a stream (4).
    StreamInvocation,
    /// The caller wants no more items (5).
    CancelInvocation,
    /// Keeps the connection open (6).
    Ping,
    /// The connection ends (7).
    Close,
    /// Messages up to a number have arrived (8).
    Ack,
    /// The number of the next message after a reconnect (9).
    Sequence,
}

impl MessageKind {
    fn from_number(number: u64) -> Option<Self> {
        Some(match number {
            1 => Self::Invocation,
            2 => Self::StreamItem,
            3 => Self::Completion,
            4 => Self::StreamInvocation,
            5 => Self::CancelInvocation,
            6 => Self::Ping,
            7 => Self::Close,
            8 => Self::Ack,
            9 => Self::Sequence,
            _ => return None,
        })
    }

    /// What follows the type in a binary message, by its name in JSON.
    const fn fields(self) -> &'static [&'static str] {
        match self {
            Self::Handshake | Self::Ping => &[],
            Self::Invocation | Self::StreamInvocation => &[
                "headers",
                "invocationId",
                "target",
                "arguments",
                "streamIds",
            ],
            Self::StreamItem => &["headers", "invocationId", "item"],
            // The result is named by its kind, see `name_result`.
            Self::Completion => &["headers", "invocationId", RESULT_KIND, RESULT],
            Self::CancelInvocation => &["headers", "invocationId"],
            Self::Close => &["error", "allowReconnect"],
            Self::Ack | Self::Sequence => &["sequenceId"],
        }
    }
}

const RESULT_KIND: &str = "resultKind";
const RESULT: &str = "result";
const RESULT_IS_ERROR: u64 = 1;

/// JSON messages one after the other; separators may have got lost.
pub(super) fn from_text(text: &str) -> Result<Decoded, SignalRError> {
    let text = text.replace(char::from(RECORD_SEPARATOR), "\n");
    let mut values = serde_json::Deserializer::from_str(&text).into_iter::<Value>();
    let mut messages = Vec::new();
    let mut read = 0;
    while let Some(Ok(value)) = values.next() {
        let Some(message) = from_json(value) else {
            break;
        };
        messages.push(message);
        read = values.byte_offset();
    }
    finish(messages, text[read..].trim().len())
}

/// Binary messages, perhaps after the handshake (which is always JSON), or
/// JSON ones that were copied as bytes.
pub(super) fn from_bytes(bytes: &[u8]) -> Result<Decoded, SignalRError> {
    let mut rest = bytes;
    let mut messages = Vec::new();
    while !rest.is_empty() {
        let Some((message, after)) = json_record(rest).or_else(|| binary_record(rest)) else {
            break;
        };
        messages.push(message);
        rest = after;
    }
    finish(messages, rest.len())
}

fn finish(messages: Vec<HubMessage>, unread_bytes: usize) -> Result<Decoded, SignalRError> {
    if messages.is_empty() {
        return Err(SignalRError::NoMessages);
    }
    Ok(Decoded {
        messages,
        unread_bytes,
    })
}

fn json_record(bytes: &[u8]) -> Option<(HubMessage, &[u8])> {
    if bytes.first() != Some(&b'{') {
        return None;
    }
    let end = bytes.iter().position(|byte| *byte == RECORD_SEPARATOR)?;
    let value = serde_json::from_slice(&bytes[..end]).ok()?;
    Some((from_json(value)?, &bytes[end + 1..]))
}

fn binary_record(bytes: &[u8]) -> Option<(HubMessage, &[u8])> {
    let (length, start) = length_prefix(bytes)?;
    let end = start.checked_add(length)?;
    let mut body = bytes.get(start..end)?;
    let value = rmpv::decode::read_value(&mut body).ok()?;
    // Something else than this protocol may look like it for a while.
    if !body.is_empty() {
        return None;
    }
    let rmpv::Value::Array(items) = value else {
        return None;
    };
    Some((from_items(items)?, &bytes[end..]))
}

/// The length at the start and how many bytes it takes.
fn length_prefix(bytes: &[u8]) -> Option<(usize, usize)> {
    let mut length: u64 = 0;
    for (at, byte) in bytes.iter().take(MAX_LENGTH_BYTES).enumerate() {
        length |= u64::from(byte & 0x7f) << (7 * at);
        if byte & 0x80 == 0 {
            return Some((usize::try_from(length).ok()?, at + 1));
        }
    }
    None
}

/// The items of a binary message as the object the JSON protocol has.
fn from_items(items: Vec<rmpv::Value>) -> Option<HubMessage> {
    let mut items = items.into_iter();
    let number = items.next()?.as_u64()?;
    let kind = MessageKind::from_number(number)?;
    let mut object = Map::new();
    object.insert("type".into(), number.into());
    for (name, item) in kind.fields().iter().zip(items) {
        let value = to_json(item);
        // Left out in JSON, too.
        let nothing = match &value {
            Value::Null => *name != RESULT && *name != "item",
            Value::Object(map) => *name == "headers" && map.is_empty(),
            Value::Array(list) => *name == "streamIds" && list.is_empty(),
            _ => false,
        };
        if !nothing {
            object.insert((*name).into(), value);
        }
    }
    name_result(&mut object);
    from_json(Value::Object(object))
}

/// A completion says by a number whether an error or a result follows.
fn name_result(object: &mut Map<String, Value>) {
    let Some(kind) = object.remove(RESULT_KIND) else {
        return;
    };
    if kind.as_u64() == Some(RESULT_IS_ERROR)
        && let Some(error) = object.remove(RESULT)
    {
        object.insert("error".into(), error);
    }
}

/// `None` if the value is no message of the protocol.
fn from_json(value: Value) -> Option<HubMessage> {
    let Value::Object(mut object) = value else {
        return None;
    };
    let kind = match object.get("type") {
        Some(number) => MessageKind::from_number(number.as_u64()?)?,
        // The answer to a handshake is empty or an error.
        None if object.is_empty()
            || object.contains_key("protocol")
            || object.contains_key("error") =>
        {
            MessageKind::Handshake
        }
        None => return None,
    };
    let target = object
        .get("target")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let mut about = None;
    if let Some(target) = &target
        && let Some(arguments) = object.get_mut("arguments")
    {
        blazor::explain(target, arguments);
        about = blazor::about(arguments);
    }
    Some(HubMessage {
        kind,
        target,
        about,
        content: Value::Object(object),
    })
}

/// `MessagePack` knows more than JSON: bytes and extensions become objects
/// that say so.
fn to_json(value: rmpv::Value) -> Value {
    match value {
        rmpv::Value::Nil => Value::Null,
        rmpv::Value::Boolean(value) => value.into(),
        rmpv::Value::Integer(number) => number
            .as_u64()
            .map(Value::from)
            .or_else(|| number.as_i64().map(Value::from))
            .unwrap_or_default(),
        rmpv::Value::F32(number) => f64::from(number).into(),
        rmpv::Value::F64(number) => number.into(),
        rmpv::Value::String(text) => String::from_utf8_lossy(text.as_bytes()).into(),
        rmpv::Value::Binary(bytes) => binary(&bytes),
        rmpv::Value::Array(items) => items.into_iter().map(to_json).collect(),
        rmpv::Value::Map(entries) => entries
            .into_iter()
            .map(|(key, value)| (key_text(key), to_json(value)))
            .collect::<Map<_, _>>()
            .into(),
        rmpv::Value::Ext(kind, bytes) => json!({ "extension": kind, "value": binary(&bytes) }),
    }
}

fn key_text(key: rmpv::Value) -> String {
    match to_json(key) {
        Value::String(text) => text,
        other => other.to_string(),
    }
}

fn binary(bytes: &[u8]) -> Value {
    json!({ "bytes": bytes.len(), BASE64: STANDARD.encode(bytes) })
}

const BASE64: &str = "base64";

/// The bytes `binary` has written.
pub(super) fn binary_of(value: &Value) -> Option<Vec<u8>> {
    STANDARD.decode(value.get(BASE64)?.as_str()?).ok()
}
