//! What a description contains that a collection has no place for.

use serde_json::Value;

use super::METHODS;
use super::schema::Document;
use crate::import::SkippedKind;

/// Parts in other files (that were not read), and calls the server makes itself.
pub(super) fn of(document: &Document<'_>, root: &Value) -> Vec<SkippedKind> {
    let mut files = Vec::new();
    other_files(root, &mut files);
    let mut left_out: Vec<SkippedKind> = files
        .into_iter()
        .map(|file| SkippedKind::OtherFile(file.to_owned()))
        .collect();
    let count = server_calls(document, root);
    if count > 0 {
        left_out.push(SkippedKind::ServerCalls(count));
    }
    left_out
}

/// The files `$ref`s point to, each once.
fn other_files<'v>(value: &'v Value, files: &mut Vec<&'v str>) {
    match value {
        Value::Object(object) => {
            let file = object
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|reference| reference.split('#').next())
                .filter(|file| !file.is_empty() && !files.contains(file));
            files.extend(file);
            for value in object.values() {
                other_files(value, files);
            }
        }
        Value::Array(values) => {
            for value in values {
                other_files(value, files);
            }
        }
        _ => {}
    }
}

/// How many webhooks and callbacks there are.
fn server_calls(document: &Document<'_>, root: &Value) -> usize {
    let entries = |value: Option<&Value>| {
        value
            .and_then(Value::as_object)
            .map_or(0, serde_json::Map::len)
    };
    let callbacks: usize = root
        .get("paths")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|paths| paths.values())
        .map(|path| document.resolve(path))
        .flat_map(|path| METHODS.iter().filter_map(|method| path.get(method)))
        .map(|operation| entries(operation.get("callbacks")))
        .sum();
    entries(root.get("webhooks")) + callbacks
}

#[cfg(test)]
#[path = "../tests/openapi_left_out.rs"]
mod tests;
