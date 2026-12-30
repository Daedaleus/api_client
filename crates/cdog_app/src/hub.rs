//! `SignalR` hubs: what goes over the WebSocket and before it is opened, in
//! the JSON form of the hub protocol. Connecting itself is in `app::sockets`.
//!
//! A hub first says over HTTP how to connect (`negotiate`), then both sides
//! agree on the protocol (`handshake`); after that each message is a record
//! ending with [`END`].
//!
//! <https://github.com/dotnet/aspnetcore/blob/main/src/SignalR/docs/specs/HubProtocol.md>

use cdog_domain::exchange::{Header, ResolvedRequest, Response};
use cdog_domain::protocol::{HttpMethod, StatusClass, auth_scheme, header, signalr};
use serde::Deserialize;
use serde_json::{Map, Value};
use url::Url;

use crate::ports::TransportError;

/// Ends every record.
const END: char = '\u{1e}';
/// Asks for the JSON form of the protocol.
pub(crate) const HANDSHAKE: &str = "{\"protocol\":\"json\",\"version\":1}\u{1e}";
/// Keeps the connection open; hubs close it after 30 seconds of silence.
pub(crate) const PING: &str = "{\"type\":6}\u{1e}";
/// What a user writes to call a method.
pub(crate) const EXAMPLE: &str = r#"{"target": "SendMessage", "arguments": ["Hello"]}"#;
/// Kinds of messages.
const INVOCATION: u64 = 1;
const STREAM_INVOCATION: u64 = 4;
const PING_KIND: u64 = 6;
/// The transport this program speaks.
const WEB_SOCKETS: &str = "WebSockets";

/// How to connect, as a hub answers to `negotiate`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Negotiated {
    /// Open the WebSocket with this token.
    Connect(String),
    /// Ask at another address (Azure `SignalR` Service) with a token of its
    /// own.
    Elsewhere { url: Url, token: String },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    error: Option<String>,
    url: Option<String>,
    access_token: Option<String>,
    connection_token: Option<String>,
    connection_id: Option<String>,
    #[serde(default)]
    available_transports: Vec<Transport>,
}

#[derive(Deserialize)]
struct Transport {
    transport: String,
}

/// Whether `url` is that of a hub.
pub(crate) fn is_hub(url: &Url) -> bool {
    signalr::SCHEMES.contains(&url.scheme())
}

/// The same request to the `http(s)` address of the hub.
pub(crate) fn over_http(request: ResolvedRequest) -> Result<ResolvedRequest, TransportError> {
    let scheme = if request.url.scheme() == signalr::SCHEME_TLS {
        "https"
    } else {
        "http"
    };
    Ok(ResolvedRequest {
        url: with_scheme(&request.url, scheme)?,
        ..request
    })
}

/// Asks the hub at `request` (its `http(s)` address) how to connect.
pub(crate) fn negotiation(request: &ResolvedRequest) -> ResolvedRequest {
    let mut request = request.clone();
    let path = format!("{}/negotiate", request.url.path().trim_end_matches('/'));
    request.url.set_path(&path);
    request
        .url
        .query_pairs_mut()
        .append_pair("negotiateVersion", "1");
    request.method = HttpMethod::Post;
    request.body = None;
    request
}

/// Reads the answer to [`negotiation`].
pub(crate) fn negotiated(response: &Response) -> Result<Negotiated, TransportError> {
    if response.status.class() != StatusClass::Success {
        return Err(TransportError::NoSocket(response.status.as_u16()));
    }
    let answer: Answer = serde_json::from_slice(&response.body)
        .map_err(|_| refused("the address answers, but not like a hub"))?;
    if let Some(error) = answer.error {
        return Err(TransportError::Hub(error));
    }
    if let Some(url) = answer.url {
        let url = Url::parse(&url).map_err(|error| TransportError::Hub(error.to_string()))?;
        let token = answer.access_token.unwrap_or_default();
        return Ok(Negotiated::Elsewhere { url, token });
    }
    let offered = |transport: &Transport| transport.transport == WEB_SOCKETS;
    if !answer.available_transports.iter().any(offered) {
        return Err(refused("the hub offers no WebSockets"));
    }
    answer
        .connection_token
        .or(answer.connection_id)
        .map(Negotiated::Connect)
        .ok_or_else(|| refused("the hub gave no connection token"))
}

/// `request` for the address and token the hub refers to. That is another
/// server, so none of the user's headers go there.
pub(crate) fn elsewhere(request: ResolvedRequest, url: Url, token: &str) -> ResolvedRequest {
    let bearer = format!("{} {token}", auth_scheme::BEARER);
    ResolvedRequest {
        url,
        headers: vec![Header::new(header::AUTHORIZATION, bearer)],
        ..request
    }
}

/// The WebSocket of the hub at `request` for the connection `token`.
pub(crate) fn socket(
    request: ResolvedRequest,
    token: &str,
) -> Result<ResolvedRequest, TransportError> {
    let scheme = if request.url.scheme() == "https" {
        "wss"
    } else {
        "ws"
    };
    let mut url = with_scheme(&request.url, scheme)?;
    url.query_pairs_mut().append_pair("id", token);
    Ok(ResolvedRequest { url, ..request })
}

/// `Url` does not allow every change of the scheme.
fn with_scheme(url: &Url, scheme: &str) -> Result<Url, TransportError> {
    let text = url.as_str();
    let rest = text.split_once(':').map_or(text, |(_, rest)| rest);
    Url::parse(&format!("{scheme}:{rest}")).map_err(|error| TransportError::Hub(error.to_string()))
}

/// Reads the answer to [`HANDSHAKE`].
pub(crate) fn accepted(record: &str) -> Result<(), TransportError> {
    let answer: Map<String, Value> = serde_json::from_str(record)
        .map_err(|_| refused("the answer to the handshake is no JSON"))?;
    match answer.get("error") {
        Some(error) => Err(TransportError::Hub(
            error.as_str().unwrap_or("handshake failed").to_owned(),
        )),
        None => Ok(()),
    }
}

/// Whether a record only keeps the connection open.
pub(crate) fn is_ping(record: &str) -> bool {
    serde_json::from_str::<Value>(record)
        .is_ok_and(|message| message.get("type").and_then(Value::as_u64) == Some(PING_KIND))
}

/// The record for a message the user wrote: a call needs only `target` and
/// `arguments`, the rest is added in front – what the user wrote stays as it
/// is, so secrets in it can still be masked. `None` if it is no message.
pub(crate) fn message(body: &str, id: u64) -> Option<String> {
    let body = body.trim();
    let given: Map<String, Value> = serde_json::from_str(body).ok()?;
    let mut added = Vec::new();
    let kind = if let Some(kind) = given.get("type") {
        kind.as_u64()?
    } else {
        added.push(format!("\"type\":{INVOCATION}"));
        INVOCATION
    };
    if [INVOCATION, STREAM_INVOCATION].contains(&kind) {
        given.get("target")?.as_str()?;
        match given.get("arguments") {
            Some(arguments) => _ = arguments.as_array()?,
            None => added.push("\"arguments\":[]".to_owned()),
        }
        if !given.contains_key("invocationId") {
            added.push(format!("\"invocationId\":\"{id}\""));
        }
    }
    if added.is_empty() {
        return Some(body.to_owned());
    }
    let rest = body.strip_prefix('{')?;
    Some(format!("{{{},{rest}", added.join(",")))
}

/// A record as it is sent.
pub(crate) fn ended(record: &str) -> String {
    format!("{record}{END}")
}

/// Records out of what arrives: a WebSocket message can hold several, or
/// only a part of one.
#[derive(Debug, Default)]
pub(crate) struct Records {
    rest: String,
}

impl Records {
    /// The records that are complete with `text`.
    pub(crate) fn add(&mut self, text: &str) -> Vec<String> {
        self.rest.push_str(text);
        let mut records: Vec<String> = self.rest.split(END).map(str::to_owned).collect();
        self.rest = records.pop().unwrap_or_default();
        records
    }
}

fn refused(why: &str) -> TransportError {
    TransportError::Hub(why.to_owned())
}

#[cfg(test)]
#[path = "tests/hub.rs"]
mod tests;
