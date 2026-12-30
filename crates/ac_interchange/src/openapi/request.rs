//! One operation of a description as a request: name, URL with variables,
//! headers, body, auth, docs and examples.

use ac_domain::auth::Auth;
use ac_domain::collection::{Body, FormField, HeaderEntry, MultipartField, Request};
use ac_domain::environment::Variable;
use ac_domain::params::QueryParam;
use ac_domain::protocol::HttpMethod;
use serde_json::Value;

use super::schema::{Direction, Document, given, is_read_only, text};
use super::security::Security;
use super::{BASE_URL, details, responses};
use crate::import::{Skipped, SkippedKind};

/// What an operation is made of.
pub(super) struct Operation<'a> {
    pub method: &'a str,
    pub path: &'a str,
    /// The path item, for parameters shared by its operations.
    pub path_item: &'a Value,
    /// The operation object itself.
    pub spec: &'a Value,
    /// The collection's auth (an operation with the same one inherits it).
    pub global_auth: &'a Auth,
}

/// The request for an operation.
pub(super) fn operation(
    document: &Document<'_>,
    operation: &Operation<'_>,
    security: &Security<'_>,
    skipped: &mut Vec<Skipped>,
) -> Request {
    let op = operation.spec;
    let name = op
        .get("summary")
        .or_else(|| op.get("operationId"))
        .and_then(Value::as_str)
        .map_or_else(
            || format!("{} {}", operation.method.to_uppercase(), operation.path),
            str::to_owned,
        );
    let mut request = Request::new(name);
    request.method = operation
        .method
        .to_uppercase()
        .parse()
        .unwrap_or(HttpMethod::Get);

    let mut url = format!("{{{{{BASE_URL}}}}}{}", path_with_variables(operation.path));
    let mut query = Vec::new();
    let parameters = parameters(document, operation);
    for parameter in &parameters {
        let Some(name) = parameter.get("name").and_then(Value::as_str) else {
            continue;
        };
        let required = parameter.get("required").and_then(Value::as_bool) == Some(true);
        let value = parameter_example(document, parameter);
        match parameter.get("in").and_then(Value::as_str) {
            Some("path") => request.variables.push(Variable::plain(name, value)),
            Some("query") if required => {
                query.push(format!("{name}={{{{{name}}}}}"));
                request.variables.push(Variable::plain(name, value));
            }
            // Not sent until the user switches it on.
            Some("query") => request.disabled_query.push(QueryParam {
                name: name.to_owned(),
                value,
            }),
            Some("header") => request.headers.push(HeaderEntry {
                name: name.to_owned(),
                value,
                enabled: required,
            }),
            _ => {}
        }
    }
    if !query.is_empty() {
        url.push('?');
        url.push_str(&query.join("&"));
    }
    request.url = url;
    let body = op.get("requestBody").map(|body| document.resolve(body));
    if let Some(body) = body {
        request.body = body_of(document, body, &request.name, skipped);
    }
    // The summary names the request; the rest documents it.
    request.docs = details::docs(document, op, &parameters, body);
    request.examples = responses::examples(document, op);
    if let Some(auth) = security.auth(op.get("security"), &request.name, skipped)
        && auth != *operation.global_auth
    {
        request.auth = auth;
    }
    request
}

/// `/pets/{id}` as `/pets/{{id}}`.
fn path_with_variables(path: &str) -> String {
    path.replace('{', "{{").replace('}', "}}")
}

/// The parameters of the path item and the operation (the operation's win).
fn parameters<'v>(document: &'v Document<'_>, operation: &'v Operation<'_>) -> Vec<&'v Value> {
    let mut all: Vec<&Value> = Vec::new();
    for source in [operation.path_item, operation.spec] {
        for parameter in source
            .get("parameters")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let parameter = document.resolve(parameter);
            let key = |p: &Value| (p.get("name").cloned(), p.get("in").cloned());
            all.retain(|known| key(known) != key(parameter));
            all.push(parameter);
        }
    }
    all
}

/// The example, default or first allowed value of a parameter; empty if the
/// description gives none. Of a list it is the first entry.
fn parameter_example(document: &Document<'_>, parameter: &Value) -> String {
    let schema = parameter
        .get("schema")
        .map(|schema| document.resolve(schema));
    let value = document
        .media_example(parameter)
        .or_else(|| schema.and_then(given).cloned())
        .or_else(|| {
            let items = document.resolve(schema?.get("items")?);
            given(items).cloned()
        });
    match value {
        Some(Value::Array(values)) => values.first().map_or_default(text),
        value => value.as_ref().map_or_default(text),
    }
}

/// The body for a request body, by its first usable media type.
fn body_of(document: &Document<'_>, body: &Value, item: &str, skipped: &mut Vec<Skipped>) -> Body {
    let Some(content) = body.get("content").and_then(Value::as_object) else {
        return Body::None;
    };
    let Some((media_type, media)) = content.iter().next() else {
        return Body::None;
    };
    let schema = media.get("schema").map(|schema| document.resolve(schema));
    let example = || -> Value {
        document
            .media_example(media)
            .or_else(|| schema.map(|schema| document.example(schema, Direction::Request)))
            .unwrap_or(Value::Null)
    };
    let kind = media_type.to_ascii_lowercase();
    if kind.contains("json") {
        let value = example();
        let text = serde_json::to_string_pretty(&value).unwrap_or_default();
        return Body::Json(if value.is_null() { String::new() } else { text });
    }
    if kind == "application/x-www-form-urlencoded" {
        return Body::Form(
            fields(document, schema)
                .into_iter()
                .map(|(name, value, _)| FormField {
                    name,
                    value,
                    enabled: true,
                })
                .collect(),
        );
    }
    if kind == "multipart/form-data" {
        return Body::Multipart(
            fields(document, schema)
                .into_iter()
                .map(|(name, value, file)| MultipartField {
                    name,
                    value: if file { String::new() } else { value },
                    enabled: true,
                    file,
                })
                .collect(),
        );
    }
    if kind == "application/octet-stream" {
        return Body::Binary(String::new());
    }
    if kind.starts_with("text/") || kind.contains("xml") {
        return Body::Text(text(&example()));
    }
    skipped.push(super::skipped(item, SkippedKind::Body(media_type.clone())));
    Body::None
}

/// The fields of a form schema: name, example value, whether it is a file.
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
            let file = matches!(
                property.get("format").and_then(Value::as_str),
                Some("binary" | "base64")
            );
            (
                name.clone(),
                text(&document.example(property, Direction::Request)),
                file,
            )
        })
        .collect()
}
