//! Swagger 2.0, the predecessor of `OpenAPI` 3: rewritten as such a
//! description, so everything after that is the same.
//!
//! - this file: the description, its operations and responses.
//! - `parameters`: parameters, which included bodies and forms back then.
//! - `schema`: schemas and security schemes.

mod parameters;
mod schema;

use serde_json::{Map, Value, json};
use url::Url;

use super::{FILES, METHODS};
use schema::converted as schema_of;

/// The key with the version.
const VERSION: &str = "swagger";
/// Format of bodies and responses that name none.
const DEFAULT_FORMAT: &str = "application/json";
/// Format of files that name none.
const FILE_FORMAT: &str = "application/octet-stream";

/// The version of a Swagger description before `OpenAPI` 3.
pub(crate) fn version(root: &Value) -> Option<String> {
    crate::import::text_of(root.get(VERSION))
}

/// The description as `OpenAPI` 3. `origin` is where it was downloaded from.
pub(crate) fn to_openapi3(root: &Value, origin: Option<&Url>) -> Value {
    let mut converted = Map::new();
    converted.insert("openapi".to_owned(), Value::from("3.0.3"));
    for key in ["info", "tags", "externalDocs", "security"] {
        if let Some(value) = root.get(key) {
            converted.insert(key.to_owned(), value.clone());
        }
    }
    if let Some(url) = server(root, origin) {
        converted.insert("servers".to_owned(), json!([{ "url": url }]));
    }
    let paths = entries(root.get("paths"))
        .map(|(path, item)| (path.clone(), path_item(root, resolved(root, item))))
        .collect();
    converted.insert("paths".to_owned(), Value::Object(paths));
    let schemas: Map<String, Value> = entries(root.get("definitions"))
        .map(|(name, definition)| (name.clone(), schema_of(definition)))
        .collect();
    let security: Map<String, Value> = entries(root.get("securityDefinitions"))
        .map(|(name, scheme)| (name.clone(), schema::security_scheme(scheme)))
        .collect();
    converted.insert(
        "components".to_owned(),
        json!({ "schemas": schemas, "securitySchemes": security }),
    );
    if let Some(files) = root.get(FILES) {
        converted.insert(FILES.to_owned(), schema::converted_file(files));
    }
    Value::Object(converted)
}

/// The entries of an object; none for anything else.
fn entries(value: Option<&Value>) -> impl Iterator<Item = (&String, &Value)> {
    value.and_then(Value::as_object).into_iter().flatten()
}

/// `value`, or the shared parameter or response it refers to.
fn resolved<'v>(root: &'v Value, value: &'v Value) -> &'v Value {
    value
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|reference| root.pointer(reference.strip_prefix('#')?))
        .unwrap_or(value)
}

/// The address from `schemes`, `host` and `basePath`. Without a host it is
/// relative to where the description is.
fn server(root: &Value, origin: Option<&Url>) -> Option<String> {
    let text = |key: &str| root.get(key).and_then(Value::as_str);
    let path = text("basePath");
    let Some(host) = text("host") else {
        return path.map(str::to_owned);
    };
    let schemes: Vec<&str> = root
        .get("schemes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let scheme = schemes
        .iter()
        .find(|scheme| **scheme == "https")
        .or_else(|| schemes.first())
        .copied()
        .or_else(|| origin.map(Url::scheme))
        .unwrap_or("https");
    Some(format!("{scheme}://{host}{}", path.unwrap_or_default()))
}

fn path_item(root: &Value, item: &Value) -> Value {
    let operations = entries(Some(item))
        .filter(|(method, _)| METHODS.contains(&method.as_str()))
        .map(|(method, spec)| (method.clone(), operation(root, item, spec)))
        .collect();
    Value::Object(operations)
}

fn operation(root: &Value, item: &Value, spec: &Value) -> Value {
    let mut converted: Map<String, Value> = entries(Some(spec))
        .filter(|(key, _)| !["consumes", "produces", "schemes"].contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let consumes = formats(root, spec, "consumes");
    let (parameters, body) = parameters::converted(root, item, spec, &consumes);
    converted.insert("parameters".to_owned(), Value::Array(parameters));
    if let Some(body) = body {
        converted.insert("requestBody".to_owned(), body);
    }
    let produces = formats(root, spec, "produces");
    let responses = entries(spec.get("responses"))
        .map(|(code, value)| (code.clone(), response(resolved(root, value), &produces)))
        .collect();
    converted.insert("responses".to_owned(), Value::Object(responses));
    Value::Object(converted)
}

/// `consumes` or `produces` of the operation, else of the description.
fn formats<'v>(root: &'v Value, spec: &'v Value, key: &str) -> Vec<&'v str> {
    let list = |value: &'v Value| value.get(key).and_then(Value::as_array);
    list(spec)
        .or_else(|| list(root))
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

fn response(response: &Value, produces: &[&str]) -> Value {
    let mut content = Map::new();
    if let Some(schema) = response.get("schema") {
        let file = schema.get("type").and_then(Value::as_str) == Some("file");
        let default = if file { FILE_FORMAT } else { DEFAULT_FORMAT };
        let formats = if produces.is_empty() {
            &[default]
        } else {
            produces
        };
        for format in formats {
            content.insert((*format).to_owned(), json!({ "schema": schema_of(schema) }));
        }
    }
    for (format, example) in entries(response.get("examples")) {
        let media = content.entry(format.clone()).or_insert_with(|| json!({}));
        media["example"] = example.clone();
    }
    let headers: Map<String, Value> = entries(response.get("headers"))
        .map(|(name, header)| {
            let description = header.get("description");
            let header = json!({ "description": description, "schema": schema_of(header) });
            (name.clone(), header)
        })
        .collect();
    json!({
        "description": response.get("description"),
        "content": content,
        "headers": headers,
    })
}

#[cfg(test)]
#[path = "../../tests/openapi_swagger2.rs"]
mod tests;
