//! gRPC calls: the request's body is the message as JSON, and so is the
//! response's. `schema` finds out how the messages look (`.proto` files of
//! the collection, else the server's reflection), `wire` sends them,
//! `status` maps the outcome to HTTP's terms, so that everything that
//! handles responses (scripts, collection runs, history) works for gRPC too.
//! `methods` lists what can be called.

mod methods;
mod schema;
mod status;
mod wire;

use std::time::Instant;

use cdog_app::TransportError;
use cdog_app::ports::GrpcMethod;
use cdog_domain::exchange::{Header, RequestBody, ResolvedRequest, Response};
use cdog_domain::protocol::{StatusCode, grpc, header, media_type};
use prost::Message;
use prost_reflect::{DynamicMessage, MethodDescriptor, SerializeOptions};
use serde_json::Value;
use url::Url;

use self::wire::{Channel, Reply};

/// What a gRPC URL points to: `grpc://host:port/package.Service/Method`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    /// Where the server is, with the HTTP scheme.
    pub origin: Url,
    /// Full name of the service.
    pub service: String,
    /// Name of the method.
    pub method: String,
}

impl Target {
    pub(crate) fn of(url: &Url) -> Result<Self, TransportError> {
        let origin = origin(url)?;
        let path = url.path().trim_matches('/');
        match path.split_once('/') {
            Some((service, method)) if !service.is_empty() && !method.contains('/') => Ok(Self {
                origin,
                service: service.to_owned(),
                method: method.to_owned(),
            }),
            _ => Err(TransportError::GrpcSchema(
                "The URL must end with /package.Service/Method.".into(),
            )),
        }
    }
}

/// Where the server of a gRPC URL is, with the HTTP scheme.
pub(crate) fn origin(url: &Url) -> Result<Url, TransportError> {
    let scheme = if url.scheme() == grpc::SCHEME_TLS {
        "https"
    } else {
        "http"
    };
    // `set_scheme` refuses to turn an unknown scheme into a known one.
    let http = format!("{scheme}{}", &url.as_str()[url.scheme().len()..]);
    let mut origin = Url::parse(&http).map_err(|error| TransportError::Other(error.to_string()))?;
    origin.set_path("/");
    origin.set_query(None);
    origin.set_fragment(None);
    Ok(origin)
}

/// The methods the `.proto` files and the server at `origin` describe,
/// within the request's time limit.
pub(crate) async fn methods(
    client: &reqwest::Client,
    origin: &Url,
    request: &ResolvedRequest,
) -> Result<Vec<GrpcMethod>, TransportError> {
    let channel = Channel::new(client, origin, &request.headers);
    let services = schema::services(&channel, request.protos.as_deref());
    let services = tokio::time::timeout(request.transport.timeout, services)
        .await
        .map_err(|_| TransportError::Timeout)??;
    Ok(methods::list(&services))
}

/// Calls the method within the request's time limit.
pub(crate) async fn call(
    client: &reqwest::Client,
    target: &Target,
    request: ResolvedRequest,
) -> Result<Response, TransportError> {
    let limit = request.transport.timeout;
    tokio::time::timeout(limit, call_now(client, target, request))
        .await
        .map_err(|_| TransportError::Timeout)?
}

async fn call_now(
    client: &reqwest::Client,
    target: &Target,
    request: ResolvedRequest,
) -> Result<Response, TransportError> {
    let channel = Channel::new(client, &target.origin, &request.headers);
    let method = schema::find(&channel, target, request.protos.as_deref()).await?;
    let messages = encode(&method, request.body.as_ref())?;
    let started = Instant::now();
    let reply = channel
        .call(&target.service, &target.method, &messages)
        .await?;
    let elapsed = started.elapsed();
    let (status, body) = answer(&method, &reply)?;
    let mut headers = reply.headers;
    // The body is not what the server sent but the same as JSON.
    headers.retain(|header| !header.name.eq_ignore_ascii_case(header::CONTENT_TYPE));
    headers.push(Header::new(header::CONTENT_TYPE, media_type::JSON));
    Ok(Response {
        status,
        headers,
        body,
        elapsed,
    })
}

/// The messages in a JSON body: one, or a list of them if the client may
/// send several. An empty body is an empty message.
fn encode(
    method: &MethodDescriptor,
    body: Option<&RequestBody>,
) -> Result<Vec<Vec<u8>>, TransportError> {
    let invalid = |error: serde_json::Error| TransportError::GrpcMessage(error.to_string());
    let text = match body {
        None => &[][..],
        Some(RequestBody::Bytes(bytes)) => bytes,
        Some(_) => return Err(TransportError::GrpcMessage("it must be JSON".into())),
    };
    let value = if text.trim_ascii().is_empty() {
        Value::Object(serde_json::Map::new())
    } else {
        serde_json::from_slice(text).map_err(invalid)?
    };
    let values = match value {
        Value::Array(values) if method.is_client_streaming() => values,
        value => vec![value],
    };
    values
        .into_iter()
        .map(|value| {
            DynamicMessage::deserialize(method.input(), value)
                .map(|message| message.encode_to_vec())
                .map_err(invalid)
        })
        .collect()
}

/// Status and body as JSON: the message, a list if the server may send
/// several – or, if it failed without any, why.
fn answer(
    method: &MethodDescriptor,
    reply: &Reply,
) -> Result<(StatusCode, Vec<u8>), TransportError> {
    let invalid = |detail: String| TransportError::Other(detail);
    let options = SerializeOptions::new().skip_default_fields(false);
    let mut messages = reply
        .messages
        .iter()
        .map(|bytes| {
            DynamicMessage::decode(method.output(), bytes.as_slice())
                .map_err(|error| invalid(error.to_string()))?
                .serialize_with_options(serde_json::value::Serializer, &options)
                .map_err(|error| invalid(error.to_string()))
        })
        .collect::<Result<Vec<Value>, _>>()?;
    let failed = reply.status != status::OK;
    let value = if messages.is_empty() && failed {
        serde_json::json!({
            "code": reply.status,
            "status": status::name(reply.status),
            "message": reply.message,
        })
    } else if method.is_server_streaming() {
        Value::Array(messages)
    } else {
        messages
            .pop()
            .ok_or_else(|| invalid("the server sent no message".into()))?
    };
    let body = serde_json::to_vec(&value).map_err(|error| invalid(error.to_string()))?;
    let status = StatusCode::new(status::to_http(reply.status))
        .map_err(|error| invalid(error.to_string()))?;
    Ok((status, body))
}

#[cfg(test)]
#[path = "../tests/grpc.rs"]
mod tests;
