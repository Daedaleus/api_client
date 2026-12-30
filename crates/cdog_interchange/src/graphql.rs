//! GraphQL bodies in other tools' files: the document plus variables, which
//! are an object in some files and its text in others.

use cdog_domain::collection::GraphQl;
use serde_json::Value;

/// Reads an object with `query`, `variables` and `operationName`.
pub(crate) fn read(body: &Value) -> GraphQl {
    let text = |key| {
        body.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    GraphQl {
        query: text("query"),
        variables: match body.get("variables") {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(text)) => text.clone(),
            Some(value) => serde_json::to_string_pretty(value).unwrap_or_default(),
        },
        operation: text("operationName"),
    }
}
