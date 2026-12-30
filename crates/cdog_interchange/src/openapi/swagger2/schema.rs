//! Schemas and security schemes of Swagger 2.0.

use serde_json::{Map, Value, json};

/// Where schemas were, and where they are now.
const DEFINITIONS: &str = "#/definitions/";
const SCHEMAS: &str = "#/components/schemas/";

/// A schema as one of `OpenAPI` 3.
pub(super) fn converted(schema: &Value) -> Value {
    let Value::Object(object) = schema else {
        return schema.clone();
    };
    let mut result = Map::new();
    for (key, value) in object {
        let value = match (key.as_str(), value) {
            ("$ref", Value::String(reference)) => match reference.strip_prefix(DEFINITIONS) {
                Some(name) => Value::from(format!("{SCHEMAS}{name}")),
                None => value.clone(),
            },
            ("type", Value::String(kind)) if kind == "file" => {
                result.insert("format".to_owned(), Value::from("binary"));
                Value::from("string")
            }
            ("discriminator", Value::String(name)) => json!({ "propertyName": name }),
            ("x-example", _) => {
                result.entry("example").or_insert_with(|| value.clone());
                continue;
            }
            ("properties", Value::Object(properties)) => properties
                .iter()
                .map(|(name, property)| (name.clone(), converted(property)))
                .collect(),
            ("allOf", Value::Array(parts)) => parts.iter().map(converted).collect(),
            ("items" | "additionalProperties", _) => converted(value),
            _ => value.clone(),
        };
        result.insert(key.clone(), value);
    }
    Value::Object(result)
}

/// The schemas in other files, wherever they are in there.
pub(super) fn converted_file(value: &Value) -> Value {
    match value {
        Value::Object(object) => {
            let inner = object
                .iter()
                .map(|(key, value)| (key.clone(), converted_file(value)))
                .collect();
            converted(&Value::Object(inner))
        }
        Value::Array(values) => values.iter().map(converted_file).collect(),
        _ => value.clone(),
    }
}

/// A security definition as a security scheme.
pub(super) fn security_scheme(scheme: &Value) -> Value {
    let text = |key: &str| scheme.get(key).and_then(Value::as_str);
    match text("type") {
        Some("basic") => json!({ "type": "http", "scheme": "basic" }),
        Some("oauth2") => {
            let flow = match text("flow") {
                Some("application") => "clientCredentials",
                Some("accessCode") => "authorizationCode",
                Some(same) => same,
                None => return scheme.clone(),
            };
            json!({ "type": "oauth2", "flows": { flow: scheme } })
        }
        _ => scheme.clone(),
    }
}
