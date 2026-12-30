//! The documented responses, kept to check real ones against them
//! (`crate::contract`). Descriptions, examples and rules that are not
//! checked are left out.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::responses::{content, is_json};
use super::schema::{Document, has_flag};
use crate::contract::ResponseContract;

/// Keys taken over as they are.
const AS_IS: [&str; 4] = ["type", "nullable", "enum", "const"];
/// Statuses whose responses never have a body.
const BODILESS: [&str; 3] = ["204", "205", "304"];
/// Keys that hold a list of schemas.
const LISTS: [&str; 3] = ["allOf", "anyOf", "oneOf"];

/// The responses of an operation by status; the schemas they share go into
/// `definitions`.
pub(super) fn responses(
    document: &Document<'_>,
    method: &str,
    operation: &Value,
    definitions: &mut Map<String, Value>,
) -> BTreeMap<String, ResponseContract> {
    let responses = operation.get("responses").and_then(Value::as_object);
    responses
        .into_iter()
        .flatten()
        .filter(|(status, _)| !status.starts_with("x-"))
        .map(|(status, response)| {
            let status = match status.as_str() {
                "default" => status.clone(),
                status => status.to_ascii_uppercase(),
            };
            // Some descriptions name a body all the same.
            let documented = if method == "head" || BODILESS.contains(&status.as_str()) {
                ResponseContract::default()
            } else {
                body(document, document.resolve(response), definitions)
            };
            (status, documented)
        })
        .collect()
}

fn body(
    document: &Document<'_>,
    response: &Value,
    definitions: &mut Map<String, Value>,
) -> ResponseContract {
    let formats = response.get("content").and_then(Value::as_object);
    let schema = content(response)
        .filter(|(media_type, _)| is_json(media_type))
        .and_then(|(_, media)| media.get("schema"));
    ResponseContract {
        schema: schema.map(|schema| checked_part(document, schema, definitions)),
        other_formats: formats.is_some_and(|formats| !formats.keys().all(|key| is_json(key))),
    }
}

/// `schema` with only what is checked. Schemas it refers to are added to
/// `definitions`.
fn checked_part(
    document: &Document<'_>,
    schema: &Value,
    definitions: &mut Map<String, Value>,
) -> Value {
    let mut kept = Map::new();
    let Some(schema) = schema.as_object() else {
        return kept.into();
    };
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str)
        && let Some(target) = document.target(reference)
    {
        if !definitions.contains_key(reference) {
            // In place first: it may refer to itself.
            definitions.insert(reference.to_owned(), Value::Null);
            let target = checked_part(document, target, definitions);
            definitions.insert(reference.to_owned(), target);
        }
        kept.insert("$ref".into(), reference.into());
    }
    for key in AS_IS {
        if let Some(value) = schema.get(key) {
            kept.insert(key.into(), value.clone());
        }
    }
    // How Swagger 2.0 says it.
    if schema.get("x-nullable") == Some(&Value::Bool(true)) {
        kept.insert("nullable".into(), true.into());
    }
    let properties = schema.get("properties").and_then(Value::as_object);
    // Never sent back; if it is, nobody documented that.
    let sent = |name: &str| {
        let property = properties.and_then(|properties| properties.get(name));
        !property.is_some_and(|property| has_flag(document.resolve(property), "writeOnly"))
    };
    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        let required = required
            .iter()
            .filter(|name| name.as_str().is_some_and(sent));
        kept.insert("required".into(), required.cloned().collect());
    }
    if let Some(properties) = properties {
        let properties: Map<String, Value> = properties
            .iter()
            .filter(|(name, _)| sent(name))
            .map(|(name, property)| {
                let property = checked_part(document, property, definitions);
                (name.clone(), property)
            })
            .collect();
        kept.insert("properties".into(), properties.into());
    }
    if let Some(items) = schema.get("items") {
        kept.insert("items".into(), checked_part(document, items, definitions));
    }
    match schema.get("additionalProperties") {
        // Names by pattern are not checked, so any may be there.
        _ if schema.contains_key("patternProperties") => {
            kept.insert("additionalProperties".into(), true.into());
        }
        Some(Value::Bool(allowed)) => {
            kept.insert("additionalProperties".into(), (*allowed).into());
        }
        Some(others) => {
            let others = checked_part(document, others, definitions);
            kept.insert("additionalProperties".into(), others);
        }
        None => {}
    }
    for key in LISTS {
        if let Some(parts) = schema.get(key).and_then(Value::as_array) {
            let parts = parts
                .iter()
                .map(|part| checked_part(document, part, definitions))
                .collect();
            kept.insert(key.into(), Value::Array(parts));
        }
    }
    kept.into()
}

#[cfg(test)]
#[path = "../tests/openapi_contract.rs"]
mod tests;
