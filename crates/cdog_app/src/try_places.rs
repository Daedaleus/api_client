//! The places of a request that can take a tried value, and putting one
//! there.
//!
//! A value goes in as a variable, so the request is resolved as always and
//! the value itself is sent as it is.

use std::collections::BTreeSet;

use cdog_domain::environment::placeholder_names;
use serde_json::Value;

use crate::error::AppError;
use crate::view::{BodyDraft, OutgoingRequest, TryPlace, TryPlaceView};

/// Stands for the value at a place that is no variable itself.
const VARIABLE: &str = "cdogTriedValue";
const PLACEHOLDER: &str = "{{cdogTriedValue}}";
/// More values of a body than anybody chooses from.
const MAX_JSON_PLACES: usize = 300;

/// The places of `request`, in the order of the editor.
pub(crate) fn places(request: &OutgoingRequest) -> Vec<TryPlaceView> {
    let mut places: Vec<TryPlaceView> = Vec::new();
    let mut add = |place, name: &str, current: &str| {
        places.push(TryPlaceView {
            place,
            name: name.to_owned(),
            current: current.to_owned(),
        });
    };
    for param in &request.path_params {
        let name = param.name.clone();
        add(TryPlace::Path { name }, &param.name, &param.value);
    }
    for (index, (name, value)) in query(&request.url).enumerate() {
        add(TryPlace::Query { index }, name, value.unwrap_or_default());
    }
    for name in variables(request) {
        let place = TryPlace::Variable { name: name.clone() };
        add(place, &name, "");
    }
    for (index, header) in request.headers.iter().enumerate() {
        if header.enabled && !header.name.trim().is_empty() {
            add(TryPlace::Header { index }, &header.name, &header.value);
        }
    }
    match &request.body {
        BodyDraft::Json { content } => {
            if let Ok(body) = serde_json::from_str(content) {
                let mut found = Vec::new();
                json_values(&body, &mut String::new(), &mut found);
                for (pointer, current) in found {
                    let name = pointer.clone();
                    add(TryPlace::Json { pointer }, &name, &current);
                }
            }
        }
        BodyDraft::Form { fields } => {
            for (index, field) in fields.iter().enumerate().filter(|(_, it)| it.enabled) {
                add(TryPlace::Field { index }, &field.name, &field.value);
            }
        }
        BodyDraft::Multipart { fields } => {
            let texts = fields.iter().enumerate();
            for (index, field) in texts.filter(|(_, it)| it.enabled && !it.file) {
                add(TryPlace::Field { index }, &field.name, &field.value);
            }
        }
        BodyDraft::None
        | BodyDraft::Text { .. }
        | BodyDraft::Binary { .. }
        | BodyDraft::GraphQl { .. } => {}
    }
    places
}

/// Puts `value` at `place`.
///
/// # Errors
/// If the request does not have this place (any more).
pub(crate) fn put(
    request: &mut OutgoingRequest,
    place: &TryPlace,
    value: &str,
) -> Result<(), AppError> {
    let mut value = value.to_owned();
    let slot = match place {
        TryPlace::Variable { name } => {
            request.overrides.push((name.clone(), value));
            return Ok(());
        }
        TryPlace::Path { name } => {
            let mut params = request.path_params.iter_mut();
            params
                .find(|param| param.name == *name)
                .map(|param| &mut param.value)
        }
        TryPlace::Header { index } => request.headers.get_mut(*index).map(|row| &mut row.value),
        TryPlace::Field { index } => match &mut request.body {
            BodyDraft::Form { fields } => fields.get_mut(*index).map(|field| &mut field.value),
            BodyDraft::Multipart { fields } => fields.get_mut(*index).map(|field| &mut field.value),
            _ => None,
        },
        TryPlace::Query { index } => {
            request.url = with_query(&request.url, *index).ok_or(AppError::TryPlaceGone)?;
            request.overrides.push((VARIABLE.to_owned(), value));
            return Ok(());
        }
        TryPlace::Json { pointer } => {
            let BodyDraft::Json { content } = &mut request.body else {
                return Err(AppError::TryPlaceGone);
            };
            (*content, value) =
                with_json(content, pointer, &value).ok_or(AppError::TryPlaceGone)?;
            request.overrides.push((VARIABLE.to_owned(), value));
            return Ok(());
        }
    };
    PLACEHOLDER.clone_into(slot.ok_or(AppError::TryPlaceGone)?);
    request.overrides.push((VARIABLE.to_owned(), value));
    Ok(())
}

/// The variables the request uses, each once; dynamic values are none.
fn variables(request: &OutgoingRequest) -> BTreeSet<String> {
    let used = (
        &request.url,
        &request.path_params,
        &request.headers,
        &request.body,
        &request.auth,
    );
    let text = serde_json::to_string(&used).unwrap_or_default();
    placeholder_names(&text)
        .filter(|name| !name.is_empty() && !name.starts_with('$'))
        .map(ToOwned::to_owned)
        .collect()
}

/// Where the query of `url` is, without `?` and `#`.
fn query_range(url: &str) -> std::ops::Range<usize> {
    let end = url.find('#').unwrap_or(url.len());
    let start = url[..end].find('?').map_or(end, |at| at + 1);
    start..end
}

/// The parameters in the query of `url`, as typed.
fn query(url: &str) -> impl Iterator<Item = (&str, Option<&str>)> {
    let parts = url[query_range(url)].split('&');
    parts
        .map(|part| match part.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (part, None),
        })
        .filter(|(name, value)| !name.is_empty() || value.is_some())
}

/// `url` with the placeholder as value of its `index`-th parameter.
fn with_query(url: &str, index: usize) -> Option<String> {
    let range = query_range(url);
    let mut params: Vec<String> = query(url)
        .map(|(name, value)| match value {
            Some(value) => format!("{name}={value}"),
            None => name.to_owned(),
        })
        .collect();
    let (name, _) = query(url).nth(index)?;
    params[index] = format!("{name}={PLACEHOLDER}");
    let (before, after) = (&url[..range.start], &url[range.end..]);
    Some(format!("{before}{}{after}", params.join("&")))
}

/// Strings, numbers, booleans and `null` in `value` with their pointers.
fn json_values(value: &Value, pointer: &mut String, found: &mut Vec<(String, String)>) {
    if found.len() >= MAX_JSON_PLACES {
        return;
    }
    let length = pointer.len();
    match value {
        Value::Object(object) => {
            for (name, value) in object {
                pointer.push('/');
                pointer.push_str(&name.replace('~', "~0").replace('/', "~1"));
                json_values(value, pointer, found);
                pointer.truncate(length);
            }
        }
        Value::Array(entries) => {
            for (index, value) in entries.iter().enumerate() {
                pointer.push('/');
                pointer.push_str(&index.to_string());
                json_values(value, pointer, found);
                pointer.truncate(length);
            }
        }
        Value::String(text) => found.push((pointer.clone(), text.clone())),
        other => found.push((pointer.clone(), other.to_string())),
    }
}

/// The body with the placeholder at `pointer`, and `value` as JSON: text
/// where text was, otherwise a number, `true` … if it is one.
fn with_json(content: &str, pointer: &str, value: &str) -> Option<(String, String)> {
    let mut body: Value = serde_json::from_str(content).ok()?;
    let slot = body.pointer_mut(pointer)?;
    let is_json = || serde_json::from_str::<Value>(value).is_ok();
    let value = if !slot.is_string() && is_json() {
        value.to_owned()
    } else {
        Value::from(value).to_string()
    };
    *slot = Value::from(PLACEHOLDER);
    let quoted = Value::from(PLACEHOLDER).to_string();
    let content = serde_json::to_string_pretty(&body).ok()?;
    Some((content.replacen(&quoted, PLACEHOLDER, 1), value))
}

#[cfg(test)]
#[path = "tests/try_places.rs"]
mod tests;
