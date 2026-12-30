//! What a description says about an operation as docs of the request:
//! parameters, body fields and responses with type, allowed values, limits
//! and meaning.

use serde_json::Value;

use super::schema::{Direction, Document, entries_of, given, text, type_of};
use super::{body, responses};
use crate::table::{Row, lines, table};

/// How deep fields are listed.
const MAX_DEPTH: usize = 4;
/// How many fields of a body are listed.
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
/// Marks what should no longer be used.
const DEPRECATED: &str = "**Deprecated**";

/// The docs of an operation; `body` is its resolved request body.
pub(super) fn docs(
    document: &Document<'_>,
    operation: &Value,
    parameters: &[&Value],
    body: Option<&Value>,
) -> String {
    let deprecated = if is_deprecated(operation) {
        DEPRECATED.to_owned()
    } else {
        String::new()
    };
    let parameters: Vec<Row> = parameters
        .iter()
        .filter_map(|parameter| parameter_row(document, parameter))
        .collect();
    let schema = body
        .and_then(body::chosen)
        .and_then(|(_, media)| media.get("schema"));
    let fields = schema.map_or_default(|schema| fields(document, schema, Direction::Request));
    [
        deprecated,
        described(operation),
        table("## Parameters", "Name", &parameters),
        table("## Body", "Name", &fields),
        body.map_or_default(|body| body::more(document, body)),
        response_docs(document, operation),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n")
}

/// Description and link to further docs of an operation or tag.
pub(super) fn described(value: &Value) -> String {
    let link = value.get("externalDocs").and_then(|docs| {
        let url = docs.get("url")?.as_str()?.trim();
        let title = description(docs).unwrap_or_else(|| url.to_owned());
        (!url.is_empty()).then(|| format!("[{title}](<{url}>)"))
    });
    [description(value), link]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The responses: what each status means, then the fields and headers.
/// Statuses with the same fields (mostly errors) share a table.
fn response_docs(document: &Document<'_>, operation: &Value) -> String {
    let mut statuses = Vec::new();
    let mut groups: Vec<(Vec<String>, String)> = Vec::new();
    let mut headers = Vec::new();
    for (code, response) in operation
        .get("responses")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let response = document.resolve(response);
        let content = responses::content(response);
        let schema = content.and_then(|(_, media)| media.get("schema"));
        let kind = match schema {
            Some(schema) => kind(document, schema),
            // Files and the like: the format says it.
            None => {
                responses::first_format(response).map_or_default(|format| format!("`{format}`"))
            }
        };
        statuses.push(Row {
            name: code.clone(),
            kind,
            description: description(response).unwrap_or_default(),
            ..Row::default()
        });
        let listed = schema
            .map_or_default(|schema| lines("Name", &fields(document, schema, Direction::Response)));
        if !listed.is_empty() {
            match groups.iter_mut().find(|(_, known)| *known == listed) {
                Some((codes, _)) => codes.push(code.clone()),
                None => groups.push((vec![code.clone()], listed)),
            }
        }
        let rows: Vec<Row> = response
            .get("headers")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(name, header)| row(document, name, document.resolve(header)))
            .collect();
        headers.push(table(&format!("### Headers of {code}"), "Name", &rows));
    }
    let fields = groups
        .into_iter()
        .map(|(codes, listed)| format!("### Fields of {}\n\n{listed}", codes.join(", ")));
    std::iter::once(table("## Responses", "Status", &statuses))
        .chain(fields)
        .chain(headers)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn parameter_row(document: &Document<'_>, parameter: &Value) -> Option<Row> {
    Some(Row {
        place: Some(parameter.get("in")?.as_str()?.to_owned()),
        required: parameter.get("required").and_then(Value::as_bool) == Some(true),
        ..row(document, parameter.get("name")?.as_str()?, parameter)
    })
}

/// A parameter or header, whose type is in its `schema`.
fn row(document: &Document<'_>, name: &str, parameter: &Value) -> Row {
    let empty = Value::Null;
    let schema = parameter.get("schema").unwrap_or(&empty);
    let resolved = document.resolve(schema);
    Row {
        name: name.to_owned(),
        kind: kind(document, resolved),
        values: values(document, resolved),
        description: meaning(&[parameter, schema, resolved]),
        ..Row::default()
    }
}

/// The fields of an object, or of the objects in a list.
fn fields(document: &Document<'_>, schema: &Value, direction: Direction) -> Vec<Row> {
    let mut fields = Fields {
        document,
        direction,
        rows: Vec::new(),
    };
    fields.add(schema, "", 0, None);
    fields.rows
}

struct Fields<'a> {
    document: &'a Document<'a>,
    direction: Direction,
    rows: Vec<Row>,
}

impl Fields<'_> {
    /// Adds the fields of `schema` below `prefix`; `variant` names the
    /// alternative that has them.
    fn add(&mut self, schema: &Value, prefix: &str, depth: usize, variant: Option<&str>) {
        let document = self.document;
        let schema = document.resolve(schema);
        if depth >= MAX_DEPTH {
            return;
        }
        if let Some(items) = schema.get("items") {
            return self.add(items, &format!("{prefix}[]"), depth + 1, variant);
        }
        let below = |name: &str| {
            if prefix.is_empty() {
                name.to_owned()
            } else {
                format!("{prefix}.{name}")
            }
        };
        let required = document.required_of(schema);
        for (name, property) in document.properties_of(schema) {
            let resolved = document.resolve(property);
            if self.direction.leaves_out(resolved) {
                continue;
            }
            let required = required.contains(&name.as_str());
            self.add_field(property, &below(name), required, depth, variant);
        }
        if let Some(entries) = entries_of(schema) {
            // Any key.
            self.add_field(entries, &below("*"), false, depth, variant);
        }
        let variants = document.variants(schema);
        let several = variants.len() > 1;
        for option in &variants {
            let name = several.then_some(option.name.as_str());
            self.add(option.schema, prefix, depth + 1, name.or(variant));
        }
    }

    fn add_field(
        &mut self,
        property: &Value,
        path: &str,
        required: bool,
        depth: usize,
        variant: Option<&str>,
    ) {
        if self.rows.len() >= MAX_FIELDS {
            return;
        }
        let resolved = self.document.resolve(property);
        let meaning = meaning(&[property, resolved]);
        self.rows.push(Row {
            name: path.to_owned(),
            kind: kind(self.document, resolved),
            required,
            values: values(self.document, resolved),
            description: match variant {
                Some(variant) => format!("({variant}) {meaning}").trim_end().to_owned(),
                None => meaning,
            },
            ..Row::default()
        });
        self.add(property, path, depth + 1, variant);
    }
}

fn is_deprecated(value: &Value) -> bool {
    value.get("deprecated").and_then(Value::as_bool) == Some(true)
}

/// The first description of `sources` (next to a `$ref`, then behind it),
/// and whether it is deprecated.
fn meaning(sources: &[&Value]) -> String {
    let text = sources.iter().find_map(|source| description(source));
    let deprecated = sources.iter().any(|source| is_deprecated(source));
    let mark = deprecated.then(|| DEPRECATED.to_owned());
    [mark, text]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
}

fn description(value: &Value) -> Option<String> {
    let text = value.get("description")?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// The type, e.g. `string (uuid)`, `integer[]` or `Card or Transfer`.
fn kind(document: &Document<'_>, schema: &Value) -> String {
    let schema = document.plain(schema);
    if let Some(items) = schema.get("items") {
        return format!("{}[]", type_of(document.plain(items)).unwrap_or_default());
    }
    let variants = document.variants(schema);
    if variants.len() > 1 {
        let names: Vec<String> = variants.into_iter().map(|variant| variant.name).collect();
        return names.join(" or ");
    }
    let name = type_of(schema).unwrap_or_default();
    match schema.get("format").and_then(Value::as_str) {
        Some(format) => format!("{name} ({format})").trim_start().to_owned(),
        None => name.to_owned(),
    }
}

/// Allowed values, default and limits; without any, an example.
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

/// A value as code.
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

#[cfg(test)]
#[path = "../tests/openapi_details.rs"]
mod tests;
