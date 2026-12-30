//! What a description says about parameters and body fields – type, allowed
//! values, limits, meaning – as tables in the docs of the request.

use serde_json::Value;

use super::schema::{Document, given, is_read_only, text, type_of};

/// How deep fields of the body are listed.
const MAX_DEPTH: usize = 4;
/// How many fields of the body are listed.
const MAX_FIELDS: usize = 200;
/// Limits as they are written behind the type.
const LIMITS: [(&str, &str); 9] = [
    ("minimum", "≥ "),
    ("exclusiveMinimum", "> "),
    ("maximum", "≤ "),
    ("exclusiveMaximum", "< "),
    ("minLength", "min. length "),
    ("maxLength", "max. length "),
    ("minItems", "min. items "),
    ("maxItems", "max. items "),
    ("pattern", "pattern "),
];

/// Marks a required one, explained below the table.
const REQUIRED: &str = " \\*";

/// A line of a table.
struct Row {
    name: String,
    /// Where a parameter goes.
    place: Option<String>,
    kind: String,
    required: bool,
    values: String,
    description: String,
}

/// The docs of an operation: its description and the tables, in Markdown.
pub(super) fn docs(
    document: &Document<'_>,
    operation: &Value,
    parameters: &[&Value],
    body: Option<&Value>,
) -> String {
    let description = operation
        .get("description")
        .and_then(Value::as_str)
        .map_or_default(str::trim);
    let parameters: Vec<Row> = parameters
        .iter()
        .filter_map(|parameter| parameter_row(document, parameter))
        .collect();
    let mut fields = Vec::new();
    let schema = body
        .and_then(|body| body.get("content")?.as_object()?.values().next())
        .and_then(|media| media.get("schema"));
    if let Some(schema) = schema {
        add_fields(document, schema, "", 0, &mut fields);
    }
    [
        description.to_owned(),
        table("Parameters", &parameters),
        table("Body", &fields),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n")
}

fn parameter_row(document: &Document<'_>, parameter: &Value) -> Option<Row> {
    let empty = Value::Null;
    let schema = document.resolve(parameter.get("schema").unwrap_or(&empty));
    Some(Row {
        name: parameter.get("name")?.as_str()?.to_owned(),
        place: Some(parameter.get("in")?.as_str()?.to_owned()),
        kind: kind(document, schema),
        required: parameter.get("required").and_then(Value::as_bool) == Some(true),
        values: values(document, schema),
        description: description(parameter)
            .or_else(|| description(schema))
            .unwrap_or_default(),
    })
}

/// The fields of `schema`, those of nested objects as `address.city` and
/// of lists as `items[].id`.
fn add_fields(
    document: &Document<'_>,
    schema: &Value,
    prefix: &str,
    depth: usize,
    rows: &mut Vec<Row>,
) {
    let schema = document.resolve(schema);
    if depth >= MAX_DEPTH {
        return;
    }
    if let Some(items) = schema.get("items") {
        return add_fields(document, items, &format!("{prefix}[]"), depth + 1, rows);
    }
    let required = document.required_of(schema);
    for (name, property) in document.properties_of(schema) {
        let property = document.resolve(property);
        if is_read_only(property) {
            continue;
        }
        if rows.len() >= MAX_FIELDS {
            return;
        }
        let path = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}.{name}")
        };
        rows.push(Row {
            name: path.clone(),
            place: None,
            kind: kind(document, property),
            required: required.contains(&name.as_str()),
            values: values(document, property),
            description: description(property).unwrap_or_default(),
        });
        add_fields(document, property, &path, depth + 1, rows);
    }
}

fn description(value: &Value) -> Option<String> {
    let text = value.get("description")?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// `string (date-time)`, `integer[]`, `object`.
fn kind(document: &Document<'_>, schema: &Value) -> String {
    let schema = document.plain(schema);
    if let Some(items) = schema.get("items") {
        return format!("{}[]", kind_of_items(document, items));
    }
    let name = type_of(schema).unwrap_or_default();
    match schema.get("format").and_then(Value::as_str) {
        Some(format) => format!("{name} ({format})").trim_start().to_owned(),
        None => name.to_owned(),
    }
}

/// The type of a list's entries; lists in lists are not followed further.
fn kind_of_items(document: &Document<'_>, items: &Value) -> String {
    type_of(document.plain(items))
        .unwrap_or_default()
        .to_owned()
}

/// Allowed values, default and limits.
fn values(document: &Document<'_>, schema: &Value) -> String {
    let schema = document.plain(schema);
    let items = schema.get("items").map(|items| document.plain(items));
    let mut parts = Vec::new();
    let allowed = schema
        .get("enum")
        .or_else(|| items?.get("enum"))
        .and_then(Value::as_array);
    if let Some(allowed) = allowed {
        let allowed: Vec<String> = allowed.iter().map(code).collect();
        parts.push(allowed.join(", "));
    }
    if let Some(default) = schema.get("default").filter(|value| !value.is_null()) {
        parts.push(format!("default {}", code(default)));
    }
    for (key, label) in LIMITS {
        // In 3.0 the exclusive limits are flags of the others.
        if let Some(limit) = schema.get(key).filter(|limit| !limit.is_boolean()) {
            parts.push(format!("{label}{}", code(limit)));
        }
    }
    if parts.is_empty()
        && let Some(example) = given(schema).filter(|value| !value.is_object() && !value.is_null())
    {
        parts.push(format!("e.g. {}", code(example)));
    }
    parts.join("; ")
}

fn code(value: &Value) -> String {
    let text = if value.is_null() {
        "null".to_owned()
    } else {
        text(value)
    };
    // Code with a backtick inside needs a longer fence.
    if text.contains('`') {
        format!("`` {text} ``")
    } else {
        format!("`{text}`")
    }
}

/// Gives the text of a column.
type Cell = fn(&Row) -> String;

/// A table without the columns nothing is said in; none if it would only
/// repeat the names.
fn table(title: &str, rows: &[Row]) -> String {
    let tells = |row: &Row| {
        [&row.kind, &row.values, &row.description]
            .iter()
            .any(|cell| !cell.is_empty())
    };
    if !rows.iter().any(tells) {
        return String::new();
    }
    let columns: [(&str, Cell); 5] = [
        ("Name", |row| {
            let mark = if row.required { REQUIRED } else { "" };
            format!("`{}`{mark}", row.name)
        }),
        ("In", |row| row.place.clone().unwrap_or_default()),
        ("Type", |row| row.kind.clone()),
        ("Values", |row| row.values.clone()),
        ("Description", |row| row.description.clone()),
    ];
    let used: Vec<_> = columns
        .into_iter()
        .filter(|(_, cell)| rows.iter().any(|row| !cell(row).is_empty()))
        .collect();
    let line = |cells: Vec<String>| format!("| {} |", cells.join(" | "));
    let mut lines = vec![
        format!("## {title}"),
        String::new(),
        line(used.iter().map(|(name, _)| (*name).to_owned()).collect()),
        line(used.iter().map(|_| "---".to_owned()).collect()),
    ];
    lines.extend(
        rows.iter()
            .map(|row| line(used.iter().map(|(_, cell)| escaped(&cell(row))).collect())),
    );
    if rows.iter().any(|row| row.required) {
        lines.extend([String::new(), format!("{} required", REQUIRED.trim())]);
    }
    lines.join("\n")
}

/// Text that stays in its cell.
fn escaped(text: &str) -> String {
    text.replace('|', "\\|")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
#[path = "../tests/openapi_details.rs"]
mod tests;
