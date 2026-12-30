//! A response compared with what is documented: status, then the body
//! against the schema. Checked are types, required fields, allowed values
//! and fields nobody documented – not limits, patterns or formats.

use std::collections::BTreeSet;
use std::fmt;

use cdog_domain::collection::ItemId;
use serde_json::{Map, Value};

use super::{Contract, RequestContract, ResponseContract};

/// The response documented for every status without its own.
const DEFAULT: &str = "default";
/// Schemas inside each other without going deeper into the value; more only
/// happens when they refer to themselves.
const MAX_DEPTH: usize = 64;
/// Longer values are cut off in a finding.
const MAX_VALUE_CHARS: usize = 60;

/// Something in a response that differs from the documentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Where, e.g. `$.items[0].price`; in a list the first entry it is in.
    pub place: String,
    /// In how many entries of lists it is.
    pub count: usize,
    /// What.
    pub kind: FindingKind,
}

/// Kinds of [`Finding`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FindingKind {
    /// This status is not documented.
    UndocumentedStatus(u16),
    /// A body is documented, but there is none.
    NoBody,
    /// JSON is documented, but the body is something else.
    NotJson,
    /// A required field is missing.
    Missing,
    /// The value has another type.
    WrongType {
        /// As documented; several are joined with `|`.
        expected: String,
        /// The type it has.
        found: &'static str,
    },
    /// The value is none of the allowed ones.
    NotAllowed(String),
    /// A field the schema rules out (`additionalProperties: false`).
    Forbidden,
    /// `null` in an optional field that is not documented to be `null`: many
    /// servers send it for a field without a value.
    Null,
    /// A field nobody documented, although the schema allows more.
    Undocumented,
}

impl FindingKind {
    /// Only worth a look: the response is still valid.
    #[must_use]
    pub fn is_hint(&self) -> bool {
        matches!(self, Self::Undocumented | Self::Null)
    }
}

impl fmt::Display for FindingKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UndocumentedStatus(status) => write!(f, "status {status} is not documented"),
            Self::NoBody => f.write_str("no body, but one is documented"),
            Self::NotJson => f.write_str("not JSON"),
            Self::Missing => f.write_str("missing"),
            Self::WrongType { expected, found } => write!(f, "expected {expected}, got {found}"),
            Self::NotAllowed(value) => write!(f, "{value} is not an allowed value"),
            Self::Forbidden => f.write_str("field is not allowed"),
            Self::Null => f.write_str("null is not documented"),
            Self::Undocumented => f.write_str("field is not documented"),
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.place, self.kind)?;
        if self.count > 1 {
            write!(f, " ({}×)", self.count)?;
        }
        Ok(())
    }
}

impl Contract {
    /// Compares a response of `request`; `None` if nothing is documented
    /// about it.
    #[must_use]
    pub fn check(&self, request: ItemId, status: u16, body: &[u8]) -> Option<Vec<Finding>> {
        let documented = self.requests.get(&request)?;
        if documented.responses.is_empty() {
            return None;
        }
        let whole = |kind| {
            vec![Finding {
                place: "$".to_owned(),
                count: 1,
                kind,
            }]
        };
        let Some(response) = documented.response(status) else {
            return Some(whole(FindingKind::UndocumentedStatus(status)));
        };
        let Some(schema) = &response.schema else {
            return Some(Vec::new());
        };
        if body.is_empty() {
            return Some(whole(FindingKind::NoBody));
        }
        let Ok(value) = serde_json::from_slice(body) else {
            return Some(if response.other_formats {
                Vec::new()
            } else {
                whole(FindingKind::NotJson)
            });
        };
        let mut found = Vec::new();
        self.value(schema, &value, "$", 0, &mut found);
        Some(summed_up(found))
    }

    /// `value` and everything in it.
    fn value(&self, schema: &Value, value: &Value, place: &str, depth: usize, out: &mut Found) {
        self.rules(schema, value, place, depth, out);
        if let Value::Object(object) = value {
            self.further_fields(schema, object, place, out);
        }
    }

    /// What `schema` says about `value`, except which fields it may have:
    /// that takes all parts of a schema together.
    fn rules(&self, schema: &Value, value: &Value, place: &str, depth: usize, out: &mut Found) {
        if depth > MAX_DEPTH || value.is_null() && flag(schema, "nullable") {
            return;
        }
        if let Some(target) = self.target(schema) {
            self.rules(target, value, place, depth + 1, out);
        }
        let types = types_of(schema);
        if !types.is_empty() && !types.iter().any(|kind| is_a(value, kind)) {
            let kind = FindingKind::WrongType {
                expected: types.join("|"),
                found: type_name(value),
            };
            out.push((place.to_owned(), kind));
            return;
        }
        let allowed = list(schema, "enum");
        let only = schema.get("const");
        if !allowed.is_empty() && !allowed.contains(value) || only.is_some_and(|only| only != value)
        {
            out.push((place.to_owned(), FindingKind::NotAllowed(short(value))));
        }
        for part in list(schema, "allOf") {
            self.rules(part, value, place, depth + 1, out);
        }
        for key in ["anyOf", "oneOf"] {
            self.closest(list(schema, key), value, place, depth + 1, out);
        }
        match value {
            Value::Object(object) => self.fields(schema, object, place, out),
            Value::Array(entries) => {
                if let Some(items) = schema.get("items") {
                    for (index, entry) in entries.iter().enumerate() {
                        self.value(items, entry, &format!("{place}[{index}]"), 0, out);
                    }
                }
            }
            _ => {}
        }
    }

    /// Of several `options` the one the value fits best.
    fn closest(
        &self,
        options: &[Value],
        value: &Value,
        place: &str,
        depth: usize,
        out: &mut Found,
    ) {
        let best = options
            .iter()
            .map(|option| {
                let mut found = Vec::new();
                self.rules(option, value, place, depth, &mut found);
                found
            })
            .min_by_key(|found| {
                let hints = found.iter().filter(|(_, kind)| kind.is_hint()).count();
                (found.len() - hints, hints)
            });
        out.extend(best.unwrap_or_default());
    }

    fn fields(&self, schema: &Value, object: &Map<String, Value>, place: &str, out: &mut Found) {
        let required = list(schema, "required");
        for name in required.iter().filter_map(Value::as_str) {
            if !object.contains_key(name) {
                out.push((field(place, name), FindingKind::Missing));
            }
        }
        let properties = schema.get("properties").and_then(Value::as_object);
        // `true` and `false` say nothing about the value itself.
        let others = schema
            .get("additionalProperties")
            .filter(|others| others.is_object());
        for (name, value) in object {
            let described = properties.and_then(|properties| properties.get(name));
            if let Some(schema) = described.or(others) {
                let place = field(place, name);
                let mut found = Vec::new();
                self.value(schema, value, &place, 0, &mut found);
                let optional = !required.iter().any(|required| required == name);
                if value.is_null() && optional && !found.is_empty() {
                    found = vec![(place, FindingKind::Null)];
                }
                out.append(&mut found);
            }
        }
    }

    /// Fields no part of `schema` knows.
    fn further_fields(
        &self,
        schema: &Value,
        object: &Map<String, Value>,
        place: &str,
        out: &mut Found,
    ) {
        let mut known = Known::default();
        self.known_fields(schema, 0, &mut known);
        // A schema without any fields does not claim to be complete.
        if known.open || known.names.is_empty() && !known.closed {
            return;
        }
        for name in object
            .keys()
            .filter(|name| !known.names.contains(name.as_str()))
        {
            let kind = if known.closed {
                FindingKind::Forbidden
            } else {
                FindingKind::Undocumented
            };
            out.push((field(place, name), kind));
        }
    }

    fn known_fields<'s>(&'s self, schema: &'s Value, depth: usize, known: &mut Known<'s>) {
        if depth > MAX_DEPTH {
            return;
        }
        if let Some(target) = self.target(schema) {
            self.known_fields(target, depth + 1, known);
        }
        let properties = schema.get("properties").and_then(Value::as_object);
        known
            .names
            .extend(properties.into_iter().flatten().map(|(name, _)| &**name));
        match schema.get("additionalProperties") {
            Some(Value::Bool(false)) => known.closed = true,
            Some(_) => known.open = true,
            None => {}
        }
        for key in ["allOf", "anyOf", "oneOf"] {
            for part in list(schema, key) {
                self.known_fields(part, depth + 1, known);
            }
        }
    }

    fn target(&self, schema: &Value) -> Option<&Value> {
        self.definitions.get(schema.get("$ref")?.as_str()?)
    }
}

impl RequestContract {
    /// The response documented for `status`: its own, that of its class
    /// (`4XX`) or the default.
    fn response(&self, status: u16) -> Option<&ResponseContract> {
        self.responses
            .get(&status.to_string())
            .or_else(|| self.responses.get(&format!("{}XX", status / 100)))
            .or_else(|| self.responses.get(DEFAULT))
    }
}

/// Findings with their place, before the same ones are counted.
type Found = Vec<(String, FindingKind)>;

/// The fields a schema knows.
#[derive(Default)]
struct Known<'s> {
    names: BTreeSet<&'s str>,
    /// Says itself that there may be others.
    open: bool,
    /// Rules out others.
    closed: bool,
}

/// The same finding in several entries of a list, once.
fn summed_up(found: Found) -> Vec<Finding> {
    let mut places = std::collections::HashMap::new();
    let mut findings: Vec<Finding> = Vec::new();
    for (place, kind) in found {
        // Which value is not allowed differs, the finding does not.
        let same = (without_indexes(&place), std::mem::discriminant(&kind));
        let index = *places.entry(same).or_insert_with(|| {
            findings.push(Finding {
                place,
                count: 0,
                kind,
            });
            findings.len() - 1
        });
        findings[index].count += 1;
    }
    findings
}

/// `$.items[].price` for `$.items[3].price`.
fn without_indexes(place: &str) -> String {
    let mut general = String::with_capacity(place.len());
    let mut in_brackets = false;
    for c in place.chars() {
        match c {
            '[' => in_brackets = true,
            ']' => in_brackets = false,
            '0'..='9' if in_brackets => continue,
            _ => {}
        }
        general.push(c);
    }
    general
}

fn field(place: &str, name: &str) -> String {
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '$' | '@'));
    if plain {
        format!("{place}.{name}")
    } else {
        format!("{place}['{name}']")
    }
}

fn flag(schema: &Value, key: &str) -> bool {
    schema.get(key).and_then(Value::as_bool) == Some(true)
}

fn list<'v>(schema: &'v Value, key: &str) -> &'v [Value] {
    schema
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The types a schema allows; none if it does not say.
fn types_of(schema: &Value) -> Vec<&str> {
    match schema.get("type") {
        Some(Value::String(kind)) => vec![kind],
        Some(Value::Array(kinds)) => kinds.iter().filter_map(Value::as_str).collect(),
        _ if schema.get("properties").is_some() => vec!["object"],
        _ if schema.get("items").is_some() => vec!["array"],
        _ => Vec::new(),
    }
}

fn is_a(value: &Value, kind: &str) -> bool {
    match kind {
        // `1.0` is a whole number too.
        "integer" => value
            .as_f64()
            .is_some_and(|number| number.fract().abs() < f64::EPSILON),
        kind => type_name(value) == kind,
    }
}

fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn short(value: &Value) -> String {
    let text = value.to_string();
    if text.chars().count() <= MAX_VALUE_CHARS {
        return text;
    }
    text.chars()
        .take(MAX_VALUE_CHARS)
        .chain(std::iter::once('…'))
        .collect()
}
