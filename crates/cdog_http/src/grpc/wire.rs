//! gRPC over HTTP/2: messages with a length in front, the status in the
//! trailers (<https://grpc.github.io/grpc/core/md_doc__p_r_o_t_o_c_o_l-_h_t_t_p2.html>).

use cdog_app::TransportError;
use cdog_domain::exchange::Header;
use http_body_util::BodyExt;
use percent_encoding::percent_decode_str;
use reqwest::header::{HeaderMap, TE};
use reqwest::{StatusCode, header};
use url::Url;

use super::status;
use crate::transport_error;

const MEDIA_TYPE: &str = "application/grpc";
const STATUS: &str = "grpc-status";
const MESSAGE: &str = "grpc-message";
/// Compression flag and length in front of each message.
const PREFIX: usize = 5;

/// Headers of an HTTP request that mean nothing for gRPC, or that the
/// protocol sets itself.
const NOT_METADATA: [&str; 4] = ["content-type", "content-length", "te", "host"];

/// How to reach a server: the client and what goes along with each call.
pub(super) struct Channel<'a> {
    client: &'a reqwest::Client,
    origin: &'a Url,
    metadata: &'a [Header],
}

/// What the server answered.
pub(super) struct Reply {
    /// Headers, then trailers.
    pub headers: Vec<Header>,
    pub messages: Vec<Vec<u8>>,
    /// The gRPC status code.
    pub status: u32,
    /// Why it failed.
    pub message: String,
}

impl<'a> Channel<'a> {
    pub(super) const fn new(
        client: &'a reqwest::Client,
        origin: &'a Url,
        metadata: &'a [Header],
    ) -> Self {
        Self {
            client,
            origin,
            metadata,
        }
    }

    /// Sends `messages` and reads everything the server answers.
    pub(super) async fn call(
        &self,
        service: &str,
        method: &str,
        messages: &[Vec<u8>],
    ) -> Result<Reply, TransportError> {
        let mut url = self.origin.clone();
        url.set_path(&format!("/{service}/{method}"));
        let mut builder = self.client.post(url);
        for Header { name, value } in self.metadata {
            if !NOT_METADATA.contains(&name.to_ascii_lowercase().as_str()) {
                builder = builder.header(name, value);
            }
        }
        let response = builder
            .header(header::CONTENT_TYPE, MEDIA_TYPE)
            .header(TE, "trailers")
            .body(frame(messages)?)
            .send()
            .await
            .map_err(|error| protocol_error(&error))?;
        if response.status() != StatusCode::OK {
            let status = response.status().as_u16();
            return Err(TransportError::GrpcProtocol(format!("HTTP {status}")));
        }
        let mut headers = to_headers(response.headers());
        // reqwest's own reader drops the trailers.
        let body = reqwest::Body::from(response)
            .collect()
            .await
            .map_err(|error| protocol_error(&error))?;
        if let Some(trailers) = body.trailers() {
            headers.extend(to_headers(trailers));
        }
        let status = value(&headers, STATUS)
            .and_then(|status| status.parse().ok())
            .ok_or_else(|| TransportError::GrpcProtocol("no gRPC status".into()))?;
        let message = value(&headers, MESSAGE)
            .map_or_default(|message| percent_decode_str(message).decode_utf8_lossy().into_owned());
        Ok(Reply {
            messages: unframe(&body.to_bytes())?,
            headers,
            status,
            message,
        })
    }
}

/// An error once connected means that the other side does not speak HTTP/2
/// as gRPC needs it.
fn protocol_error(error: &reqwest::Error) -> TransportError {
    match transport_error(error) {
        TransportError::Other(detail) => TransportError::GrpcProtocol(detail),
        other => other,
    }
}

impl Reply {
    /// Whether the server does not know the service or method.
    pub(super) const fn is_unimplemented(&self) -> bool {
        self.status == status::UNIMPLEMENTED
    }
}

fn value<'a>(headers: &'a [Header], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|header| header.name == name)
        .map(|header| header.value.as_str())
}

fn to_headers(map: &HeaderMap) -> Vec<Header> {
    map.iter()
        .map(|(name, value)| Header::new(name.as_str(), String::from_utf8_lossy(value.as_bytes())))
        .collect()
}

pub(super) fn frame(messages: &[Vec<u8>]) -> Result<Vec<u8>, TransportError> {
    let mut bytes = Vec::new();
    for message in messages {
        let length = u32::try_from(message.len())
            .map_err(|_| TransportError::GrpcMessage("it is larger than 4 GiB".into()))?;
        bytes.push(0);
        bytes.extend(length.to_be_bytes());
        bytes.extend(message);
    }
    Ok(bytes)
}

pub(super) fn unframe(mut bytes: &[u8]) -> Result<Vec<Vec<u8>>, TransportError> {
    let broken = || TransportError::Other("the gRPC response ends within a message".into());
    let mut messages = Vec::new();
    while !bytes.is_empty() {
        let (prefix, rest) = bytes.split_first_chunk::<PREFIX>().ok_or_else(broken)?;
        let [compressed, length @ ..] = *prefix;
        if compressed != 0 {
            // Not offered in the request, so no server should do it.
            return Err(TransportError::Other(
                "the gRPC response is compressed".into(),
            ));
        }
        let length = usize::try_from(u32::from_be_bytes(length)).map_err(|_| broken())?;
        let (message, rest) = rest.split_at_checked(length).ok_or_else(broken)?;
        messages.push(message.to_vec());
        bytes = rest;
    }
    Ok(messages)
}
