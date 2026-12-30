//! Parameters of an operation: path parameters and required query parameters
//! as variables, optional ones switched off, headers and cookies as headers.

use cdog_domain::auth::KeyPlacement;
use cdog_domain::collection::{HeaderEntry, Request};
use cdog_domain::environment::Variable;
use cdog_domain::params::QueryParam;
use serde_json::Value;

use super::schema::{Direction, Document, given, text};
use super::security::ApiKey;

/// The header cookies are sent in.
const COOKIE: &str = "Cookie";

/// The parameters of the path and the operation; the operation's own win.
pub(super) fn of<'v>(
    document: &'v Document<'_>,
    path_item: &'v Value,
    operation: &'v Value,
) -> Vec<&'v Value> {
    let mut all: Vec<&Value> = Vec::new();
    for source in [path_item, operation] {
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

/// Adds `parameters` to `request`; its URL has to be complete otherwise.
pub(super) fn add(document: &Document<'_>, parameters: &[&Value], request: &mut Request) {
    let mut query = Vec::new();
    let mut cookies = [Vec::new(), Vec::new()];
    for parameter in parameters {
        let Some(name) = parameter.get("name").and_then(Value::as_str) else {
            continue;
        };
        let required = parameter.get("required").and_then(Value::as_bool) == Some(true);
        let place = parameter.get("in").and_then(Value::as_str);
        let mut values = values(document, parameter, place).into_iter();
        let value = values.next().unwrap_or_default();
        let off = |value| QueryParam {
            name: name.to_owned(),
            value,
        };
        match place {
            Some("path") => request.variables.push(Variable::plain(name, value)),
            Some("query") => {
                if required {
                    query.push(format!("{name}={{{{{name}}}}}"));
                    request.variables.push(Variable::plain(name, value));
                } else {
                    // Not sent until the user switches it on.
                    request.disabled_query.push(off(value));
                }
                request.disabled_query.extend(values.map(off));
            }
            Some("header") => request.headers.push(HeaderEntry {
                name: name.to_owned(),
                value,
                enabled: required,
            }),
            Some("cookie") => cookies[usize::from(required)].push(format!("{name}={value}")),
            _ => {}
        }
    }
    if !query.is_empty() {
        request.url.push('?');
        request.url.push_str(&query.join("&"));
    }
    let [optional, required] = cookies;
    for (pairs, enabled) in [(required, true), (optional, false)] {
        if !pairs.is_empty() {
            request.headers.push(HeaderEntry {
                name: COOKIE.to_owned(),
                value: pairs.join("; "),
                enabled,
            });
        }
    }
}

/// Adds an API key the operation needs next to its auth; the description may
/// have listed it as a parameter already.
pub(super) fn add_key(key: ApiKey, request: &mut Request) {
    match key.placement {
        KeyPlacement::Header => {
            request
                .headers
                .retain(|header| !header.name.eq_ignore_ascii_case(&key.name));
            request.headers.push(HeaderEntry {
                name: key.name,
                value: key.value,
                enabled: true,
            });
        }
        KeyPlacement::Query => {
            request
                .disabled_query
                .retain(|param| param.name != key.name);
            let start = format!("{}=", key.name);
            let query = request.url.split_once('?').map(|(_, query)| query);
            if query.is_some_and(|query| query.split('&').any(|pair| pair.starts_with(&start))) {
                return;
            }
            request.url.push(if query.is_some() { '&' } else { '?' });
            request.url.push_str(&start);
            request.url.push_str(&key.value);
        }
    }
}

/// The values to send: several if a list repeats the parameter, else one.
fn values(document: &Document<'_>, parameter: &Value, place: Option<&str>) -> Vec<String> {
    let Some(value) = value(document, parameter) else {
        return Vec::new();
    };
    let Value::Array(items) = value else {
        return vec![text(&value)];
    };
    let items: Vec<String> = items.iter().map(text).collect();
    let style = parameter.get("style").and_then(Value::as_str);
    let repeats = parameter
        .get("explode")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| style.is_none_or(|style| style == "form"));
    if place == Some("query") && repeats {
        return items;
    }
    let separator = match style {
        Some("spaceDelimited") => " ",
        Some("pipeDelimited") => "|",
        _ => ",",
    };
    vec![items.join(separator)]
}

/// Example, default or first allowed value of a parameter; for a list
/// without one, that of its items.
fn value(document: &Document<'_>, parameter: &Value) -> Option<Value> {
    let schema = parameter
        .get("schema")
        .map(|schema| document.resolve(schema));
    document
        .media_example(parameter)
        .or_else(|| schema.and_then(given).cloned())
        .or_else(|| {
            let items = document.resolve(schema?.get("items")?);
            given(items).cloned()
        })
        .or_else(|| {
            // Written in a format of its own, mostly JSON.
            let media = parameter.get("content")?.as_object()?.values().next()?;
            let value = document.media_example(media).or_else(|| {
                let schema = media.get("schema")?;
                Some(document.example(schema, Direction::Request))
            })?;
            Some(Value::String(text(&value)))
        })
}

#[cfg(test)]
#[path = "../tests/openapi_parameters.rs"]
mod tests;
