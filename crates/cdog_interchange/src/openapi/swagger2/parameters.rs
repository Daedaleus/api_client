//! Parameters of Swagger 2.0. `in: body` is the body, `in: formData` a field
//! of a form; the type of the others is not in a `schema`.

use serde_json::{Map, Value, json};

use super::schema::converted as schema_of;
use super::{DEFAULT_FORMAT, entries, resolved};

const URL_ENCODED: &str = "application/x-www-form-urlencoded";
const MULTIPART: &str = "multipart/form-data";
/// What belongs to the parameter itself; the rest describes its type.
const OWN_KEYS: [&str; 5] = ["name", "in", "description", "required", "deprecated"];

/// The parameters of an operation and its path as those of `OpenAPI` 3, and
/// the body.
pub(super) fn converted(
    root: &Value,
    item: &Value,
    spec: &Value,
    consumes: &[&str],
) -> (Vec<Value>, Option<Value>) {
    let mut parameters = Vec::new();
    let mut form = Vec::new();
    let mut body = None;
    for parameter in listed(root, item, spec) {
        match parameter.get("in").and_then(Value::as_str) {
            Some("body") => body = Some(body_of(parameter, consumes)),
            Some("formData") => form.push(parameter),
            _ => parameters.push(plain(parameter)),
        }
    }
    let form = (!form.is_empty()).then(|| form_of(&form, consumes));
    (parameters, body.or(form))
}

/// The operation's own parameters win over those of the path.
fn listed<'v>(root: &'v Value, item: &'v Value, spec: &'v Value) -> Vec<&'v Value> {
    let mut all: Vec<&Value> = Vec::new();
    let sources = [item, spec].into_iter();
    for parameter in sources
        .filter_map(|source| source.get("parameters")?.as_array())
        .flatten()
    {
        let parameter = resolved(root, parameter);
        let key = |p: &Value| (p.get("name").cloned(), p.get("in").cloned());
        all.retain(|known| key(known) != key(parameter));
        all.push(parameter);
    }
    all
}

fn plain(parameter: &Value) -> Value {
    let mut converted: Map<String, Value> = entries(Some(parameter))
        .filter(|(key, _)| OWN_KEYS.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    converted.insert("schema".to_owned(), type_of(parameter));
    // How a list is written; separated by commas unless it says otherwise.
    let format = parameter.get("collectionFormat").and_then(Value::as_str);
    let (style, repeats) = match format {
        Some("multi") => (None, true),
        Some("ssv") => (Some("spaceDelimited"), false),
        Some("pipes") => (Some("pipeDelimited"), false),
        _ => (None, false),
    };
    converted.insert("explode".to_owned(), Value::Bool(repeats));
    if let Some(style) = style {
        converted.insert("style".to_owned(), Value::from(style));
    }
    Value::Object(converted)
}

/// The type of a parameter as a schema.
fn type_of(parameter: &Value) -> Value {
    let described = entries(Some(parameter))
        .filter(|(key, _)| !OWN_KEYS.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    schema_of(&Value::Object(described))
}

fn body_of(parameter: &Value, consumes: &[&str]) -> Value {
    let mut formats: Vec<&str> = consumes
        .iter()
        .copied()
        .filter(|format| ![URL_ENCODED, MULTIPART].contains(format))
        .collect();
    if formats.is_empty() {
        formats.push(DEFAULT_FORMAT);
    }
    let schema = parameter.get("schema").map(schema_of);
    let content: Map<String, Value> = formats
        .into_iter()
        .map(|format| {
            let mut media = json!({ "schema": schema });
            // Not in the standard, but common.
            let example = parameter
                .get("x-examples")
                .and_then(|examples| examples.get(format))
                .or_else(|| parameter.get("x-example"));
            if let Some(example) = example {
                media["example"] = example.clone();
            }
            (format.to_owned(), media)
        })
        .collect();
    json!({ "description": parameter.get("description"), "content": content })
}

fn form_of(fields: &[&Value], consumes: &[&str]) -> Value {
    let is_file = |field: &&&Value| field.get("type").and_then(Value::as_str) == Some("file");
    let format = if fields.iter().any(|field| is_file(&field)) {
        MULTIPART
    } else {
        let mut offered = consumes.iter().copied();
        offered
            .find(|format| [URL_ENCODED, MULTIPART].contains(format))
            .unwrap_or(URL_ENCODED)
    };
    let mut properties = Map::new();
    let mut required = Vec::new();
    for field in fields {
        let Some(name) = field.get("name").and_then(Value::as_str) else {
            continue;
        };
        let mut property = type_of(field);
        if let Some(description) = field.get("description") {
            property["description"] = description.clone();
        }
        properties.insert(name.to_owned(), property);
        if field.get("required").and_then(Value::as_bool) == Some(true) {
            required.push(name);
        }
    }
    let schema = json!({ "type": "object", "properties": properties, "required": required });
    json!({ "content": { format: { "schema": schema } } })
}
