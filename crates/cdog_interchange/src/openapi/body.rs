//! The body of an operation. A request has one, so what else the description
//! offers – further examples, variants, formats – goes into the docs.

use cdog_domain::collection::{Body, FormField, HeaderEntry, MultipartField};
use cdog_domain::protocol::{header, media_type};
use serde_json::Value;

use super::schema::{Direction, Document, is_read_only, text};
use crate::import::{Skipped, SkippedKind};

/// How many further examples go into the docs.
const MAX_EXAMPLES: usize = 10;

/// How a media type is edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Json,
    Form,
    Multipart,
    Binary,
    Text,
}

impl Kind {
    fn of(media_type: &str) -> Option<Self> {
        let media_type = essence(media_type);
        let (group, _) = media_type.split_once('/').unwrap_or_default();
        Some(match media_type.as_str() {
            // Anything goes: what the schema describes is written as JSON.
            "*/*" | "application/*" => Self::Json,
            media_type::FORM => Self::Form,
            "multipart/form-data" => Self::Multipart,
            "application/octet-stream" | "application/pdf" | "application/zip" => Self::Binary,
            kind if kind.contains("json") => Self::Json,
            kind if group == "text" || kind.contains("xml") => Self::Text,
            _ if ["image", "audio", "video"].contains(&group) => Self::Binary,
            _ => return None,
        })
    }

    /// What is sent as `Content-Type` without a header that says otherwise.
    fn is_default(self, media_type: &str) -> bool {
        match self {
            Self::Json => media_type == media_type::JSON,
            Self::Text => media_type == "text/plain",
            Self::Binary => media_type == "application/octet-stream",
            Self::Form | Self::Multipart => true,
        }
    }
}

/// A media type without its parameters.
fn essence(media_type: &str) -> String {
    let essence = media_type.split(';').next().unwrap_or(media_type);
    essence.trim().to_ascii_lowercase()
}

fn content(body: &Value) -> impl Iterator<Item = (&str, &Value)> {
    body.get("content")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(media_type, media)| (media_type.as_str(), media))
}

/// The format the request uses: JSON if it is offered, else the first the
/// app can edit, else the first.
pub(super) fn chosen(body: &Value) -> Option<(&str, &Value)> {
    content(body)
        .find(|(media_type, _)| Kind::of(media_type) == Some(Kind::Json))
        .or_else(|| content(body).find(|(media_type, _)| Kind::of(media_type).is_some()))
        .or_else(|| content(body).next())
}

/// The body with its example, and the `Content-Type` if it is not the usual
/// one of such a body.
pub(super) fn of(
    document: &Document<'_>,
    body: &Value,
    item: &str,
    skipped: &mut Vec<Skipped>,
) -> (Body, Option<HeaderEntry>) {
    let Some((media_type, media)) = chosen(body) else {
        return (Body::None, None);
    };
    let Some(kind) = Kind::of(media_type) else {
        let what = SkippedKind::Body(media_type.to_owned());
        skipped.push(super::skipped(item, what));
        return (Body::None, None);
    };
    let schema = media.get("schema");
    let example = || {
        document
            .media_example(media)
            .or_else(|| schema.map(|schema| document.example(schema, Direction::Request)))
            .unwrap_or(Value::Null)
    };
    let content = match kind {
        Kind::Json => Body::Json(json(&example())),
        Kind::Form => Body::Form(
            fields(document, schema)
                .into_iter()
                .map(|(name, value, _)| FormField {
                    name,
                    value,
                    enabled: true,
                })
                .collect(),
        ),
        Kind::Multipart => Body::Multipart(
            fields(document, schema)
                .into_iter()
                .map(|(name, value, file)| MultipartField {
                    name,
                    value: if file { String::new() } else { value },
                    enabled: true,
                    file,
                })
                .collect(),
        ),
        Kind::Binary => Body::Binary(String::new()),
        // An object is no text: how it is written, only an example can tell.
        Kind::Text => Body::Text(match example() {
            Value::Object(_) | Value::Array(_) => String::new(),
            value => text(&value),
        }),
    };
    let sent = essence(media_type);
    let header = (!sent.contains('*') && !kind.is_default(&sent)).then(|| HeaderEntry {
        name: header::CONTENT_TYPE.to_owned(),
        value: sent,
        enabled: true,
    });
    (content, header)
}

/// JSON to edit; nothing for `null`.
fn json(value: &Value) -> String {
    if value.is_null() {
        return String::new();
    }
    serde_json::to_string_pretty(value).unwrap_or_default()
}

/// Name, example and whether it is a file, per property of a form.
fn fields(document: &Document<'_>, schema: Option<&Value>) -> Vec<(String, String, bool)> {
    let Some(schema) = schema else {
        return Vec::new();
    };
    document
        .properties_of(schema)
        .into_iter()
        .filter(|(_, property)| !is_read_only(document.resolve(property)))
        .map(|(name, property)| {
            let property = document.resolve(property);
            (
                name.clone(),
                text(&document.example(property, Direction::Request)),
                document.is_file(property),
            )
        })
        .collect()
}

/// What the request itself does not show: other examples or variants of the
/// body and the other formats, as docs.
pub(super) fn more(document: &Document<'_>, body: &Value) -> String {
    let Some((media_type, media)) = chosen(body) else {
        return String::new();
    };
    let language = match Kind::of(media_type) {
        Some(Kind::Json) => "json",
        _ => "",
    };
    let mut parts = Vec::new();
    let others: Vec<String> = content(body)
        .filter(|(other, _)| *other != media_type)
        .map(|(other, _)| format!("`{other}`"))
        .collect();
    if !others.is_empty() {
        parts.push(format!("Also accepted: {}", others.join(", ")));
    }
    let examples = other_examples(document, media);
    if !examples.is_empty() {
        parts.push("## More body examples".to_owned());
    }
    for (name, value) in examples.into_iter().take(MAX_EXAMPLES) {
        let text = match value {
            Value::String(text) => text,
            value => json(&value),
        };
        // Longer than any fence inside.
        let fence = if text.contains("```") { "~~~~" } else { "```" };
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        parts.push(format!("### {name}\n\n{fence}{language}\n{text}\n{fence}"));
    }
    parts.join("\n\n")
}

fn other_examples(document: &Document<'_>, media: &Value) -> Vec<(String, Value)> {
    let named = document.named_examples(media);
    if !named.is_empty() {
        // Without an `example` of its own the first one is the body.
        let shown = usize::from(media.get("example").is_none());
        return named
            .into_iter()
            .skip(shown)
            .map(|(name, value)| (name.to_owned(), value.clone()))
            .collect();
    }
    let Some(schema) = media.get("schema") else {
        return Vec::new();
    };
    if media.get("example").is_some() || document.has_given(schema) {
        return Vec::new();
    }
    document
        .variants(schema)
        .into_iter()
        .skip(1)
        .map(|variant| {
            let value = document.variant_example(schema, variant.schema, Direction::Request);
            (variant.name, value)
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/openapi_body.rs"]
mod tests;
