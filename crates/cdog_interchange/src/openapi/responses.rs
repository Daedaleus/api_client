//! Responses of an operation as examples of its request: those of the
//! description, or one built from the schema.

use cdog_domain::example::ResponseExample;
use cdog_domain::exchange::Header;
use cdog_domain::protocol::{StatusCode, header};
use serde_json::Value;

use super::schema::{Direction, Document, text};

/// The examples, in the order of the description.
pub(super) fn examples(document: &Document<'_>, operation: &Value) -> Vec<ResponseExample> {
    let responses = operation.get("responses").and_then(Value::as_object);
    let mut examples = Vec::new();
    for (code, response) in responses.into_iter().flatten() {
        let Some(status) = status(code) else {
            continue;
        };
        let response = document.resolve(response);
        let Some((media_type, media)) = content(response) else {
            continue;
        };
        let name = response
            .get("description")
            .and_then(Value::as_str)
            .and_then(|text| text.lines().next())
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .unwrap_or(code);
        let mut add = |name: &str, value: &Value| {
            examples.push(ResponseExample {
                name: name.to_owned(),
                status,
                headers: vec![Header::new(header::CONTENT_TYPE, media_type)],
                body: body(media_type, value),
            });
        };
        let named = document.named_examples(media);
        if named.is_empty() {
            let value = document.media_example(media).or_else(|| {
                let schema = media.get("schema")?;
                Some(document.example(schema, Direction::Response))
            });
            if let Some(value) = value.filter(|value| !value.is_null()) {
                add(name, &value);
            }
        }
        for (label, value) in named {
            add(&format!("{name} – {label}"), value);
        }
    }
    examples
}

/// `200`, or the first of a range like `2XX`; `default` is no status.
fn status(code: &str) -> Option<StatusCode> {
    let code = code.to_ascii_uppercase().replace("XX", "00");
    StatusCode::new(code.parse().ok()?).ok()
}

/// The content to show: JSON if there is any, else the first text.
pub(super) fn content(response: &Value) -> Option<(&str, &Value)> {
    let content = response.get("content")?.as_object()?;
    let find = |wanted: fn(&str) -> bool| {
        content
            .iter()
            .find(|(media_type, _)| wanted(media_type))
            .map(|(media_type, media)| (media_type.as_str(), media))
    };
    find(is_json)
        // Any content: what the schema describes is shown as JSON.
        .or_else(|| {
            find(|media_type| media_type == "*/*").map(|(_, media)| ("application/json", media))
        })
        .or_else(|| {
            find(|media_type| media_type.starts_with("text/") || media_type.contains("xml"))
        })
}

/// The first format of a response, whatever it is.
pub(super) fn first_format(response: &Value) -> Option<&str> {
    let mut formats = response.get("content")?.as_object()?.keys();
    formats.next().map(String::as_str)
}

/// Whether a media type is JSON, e.g. `application/problem+json`.
pub(super) fn is_json(media_type: &str) -> bool {
    media_type.to_ascii_lowercase().contains("json")
}

fn body(media_type: &str, value: &Value) -> String {
    match value {
        // An example of JSON given as text is that text.
        Value::String(text) if text.trim_start().starts_with(['{', '[']) => text.clone(),
        value if is_json(media_type) => serde_json::to_string_pretty(value).unwrap_or_default(),
        value => text(value),
    }
}

#[cfg(test)]
#[path = "../tests/openapi_responses.rs"]
mod tests;
