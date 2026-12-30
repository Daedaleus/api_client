//! `$ref`s inside the description and example values built from schemas.

use percent_encoding::percent_decode_str;
use serde_json::Value;

/// How many `$ref`s in a row are followed before giving up.
const MAX_REFS: usize = 16;

/// The whole description, for resolving `$ref`s.
pub(super) struct Document<'a> {
    root: &'a Value,
}

impl<'a> Document<'a> {
    pub(super) fn new(root: &'a Value) -> Self {
        Self { root }
    }

    /// `value`, or what its `$ref` (`#/components/...`) points to.
    pub(super) fn resolve<'v>(&'v self, mut value: &'v Value) -> &'v Value
    where
        'a: 'v,
    {
        for _ in 0..MAX_REFS {
            let Some(target) = value
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|reference| self.target(reference))
            else {
                return value;
            };
            value = target;
        }
        value
    }

    /// What a `$ref` like `#/components/...` points to.
    pub(super) fn target(&self, reference: &str) -> Option<&'a Value> {
        self.root.pointer(&unescape(reference.strip_prefix('#')?))
    }

    /// The security scheme `name` of `components.securitySchemes`.
    pub(super) fn scheme(&self, name: &str) -> Option<&'a Value> {
        self.root
            .get("components")?
            .get("securitySchemes")?
            .get(name)
    }

    /// All security schemes, in the order of the description.
    pub(super) fn schemes(&self) -> impl Iterator<Item = (&'a String, &'a Value)> {
        self.root
            .pointer("/components/securitySchemes")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
    }

    /// The example of a parameter or of some content (`example`, or the first
    /// of `examples`).
    pub(super) fn media_example(&self, media: &Value) -> Option<Value> {
        media.get("example").cloned().or_else(|| {
            self.named_examples(media)
                .first()
                .map(|(_, value)| (*value).clone())
        })
    }

    /// The `examples` with their summary or else their key.
    pub(super) fn named_examples<'v>(&'v self, media: &'v Value) -> Vec<(&'v str, &'v Value)>
    where
        'a: 'v,
    {
        media
            .get("examples")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(key, example)| {
                let example = self.resolve(example);
                let summary = example.get("summary").and_then(Value::as_str);
                Some((summary.unwrap_or(key), example.get("value")?))
            })
            .collect()
    }

    /// `schema` without what only says that it may be null: the one real
    /// option of `anyOf`/`oneOf`, or the one part of `allOf`.
    pub(super) fn plain<'v>(&'v self, schema: &'v Value) -> &'v Value
    where
        'a: 'v,
    {
        let schema = self.resolve(schema);
        for key in ["anyOf", "oneOf", "allOf"] {
            let options = schema.get(key).and_then(Value::as_array);
            let mut real = options
                .into_iter()
                .flatten()
                .map(|option| self.resolve(option))
                .filter(|option| !is_null(option));
            if let (Some(only), None) = (real.next(), real.next()) {
                return only;
            }
        }
        schema
    }

    /// The alternatives of a schema (`oneOf`, `anyOf`) without `null`.
    pub(super) fn variants<'v>(&'v self, schema: &'v Value) -> Vec<Variant<'v>>
    where
        'a: 'v,
    {
        let schema = self.resolve(schema);
        ["oneOf", "anyOf"]
            .iter()
            .filter_map(|key| schema.get(key)?.as_array())
            .flatten()
            .filter(|option| !is_null(self.resolve(option)))
            .enumerate()
            .map(|(index, option)| Variant {
                name: self.name_of(option, index),
                schema: option,
            })
            .collect()
    }

    fn name_of(&self, option: &Value, index: usize) -> String {
        let title = self.resolve(option).get("title").and_then(Value::as_str);
        title
            .or_else(|| referenced_name(option))
            .map_or_else(|| format!("Variant {}", index + 1), str::to_owned)
    }

    /// Whether the schema itself says what a value looks like.
    pub(super) fn has_given(&self, schema: &Value) -> bool {
        given(self.resolve(schema)).is_some()
    }

    /// Whether a form field is a file, or a list of files.
    pub(super) fn is_file(&self, property: &Value) -> bool {
        let property = self.plain(property);
        let property = property
            .get("items")
            .map_or(property, |items| self.plain(items));
        let format = property.get("format").and_then(Value::as_str);
        matches!(format, Some("binary" | "base64")) || property.get("contentMediaType").is_some()
    }

    /// The names of the required properties (following `$ref`s and `allOf`).
    pub(super) fn required_of<'v>(&'v self, schema: &'v Value) -> Vec<&'v str>
    where
        'a: 'v,
    {
        let schema = self.resolve(schema);
        let list = |key: &str| {
            schema
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        };
        let mut all: Vec<&str> = list("required").filter_map(Value::as_str).collect();
        for part in list("allOf") {
            all.extend(self.required_of(part));
        }
        all
    }

    /// The properties of an object schema (following `$ref`s and `allOf`).
    pub(super) fn properties_of<'v>(&'v self, schema: &'v Value) -> Vec<(&'v String, &'v Value)>
    where
        'a: 'v,
    {
        let schema = self.resolve(schema);
        let mut all: Vec<_> = properties(schema).collect();
        for part in schema
            .get("allOf")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            all.extend(self.properties_of(part));
        }
        all
    }
}

/// One of several schemas a value may have.
pub(super) struct Variant<'v> {
    /// Its title, or the name it is referred to by.
    pub name: String,
    /// As listed, so mostly a `$ref`.
    pub schema: &'v Value,
}

/// The last part of a `$ref`.
pub(super) fn referenced_name(schema: &Value) -> Option<&str> {
    schema.get("$ref")?.as_str()?.rsplit('/').next()
}

/// Which way a value goes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    Request,
    Response,
}

impl Direction {
    pub(super) fn leaves_out(self, property: &Value) -> bool {
        match self {
            Self::Request => is_read_only(property),
            Self::Response => has_flag(property, "writeOnly"),
        }
    }
}

/// Whether only the server sets the property.
pub(super) fn is_read_only(property: &Value) -> bool {
    has_flag(property, "readOnly")
}

pub(super) fn has_flag(property: &Value, flag: &str) -> bool {
    property.get(flag).and_then(Value::as_bool) == Some(true)
}

/// The value a schema gives itself: its example, the only or default one, or
/// the first allowed one.
pub(super) fn given(schema: &Value) -> Option<&Value> {
    let first = |key: &str| schema.get(key).and_then(Value::as_array)?.first();
    schema
        .get("example")
        .or_else(|| first("examples"))
        .or_else(|| schema.get("const"))
        // `null` only says that the value may be left out.
        .or_else(|| schema.get("default").filter(|value| !value.is_null()))
        .or_else(|| first("enum"))
}

/// The schema of `null` (3.1).
pub(super) fn is_null(schema: &Value) -> bool {
    schema.get("type").and_then(Value::as_str) == Some("null")
}

/// The type of a schema; `object` if it only lists properties. In 3.1 the
/// type may be a list (`["string", "null"]`): the first that is not null.
pub(super) fn type_of(schema: &Value) -> Option<&str> {
    match schema.get("type") {
        Some(Value::String(kind)) => Some(kind),
        Some(Value::Array(kinds)) => kinds
            .iter()
            .filter_map(Value::as_str)
            .find(|kind| *kind != "null"),
        _ if schema.get("items").is_some() => Some("array"),
        _ => {
            (schema.get("properties").is_some() || entries_of(schema).is_some()).then_some("object")
        }
    }
}

pub(super) fn properties(schema: &Value) -> impl Iterator<Item = (&String, &Value)> {
    schema
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
}

/// A JSON pointer from a `$ref`: URL-encoded spaces decoded (`~1` and `~0`
/// are handled by the pointer lookup itself).
fn unescape(pointer: &str) -> String {
    percent_decode_str(pointer).decode_utf8_lossy().into_owned()
}

/// Text for a parameter or form field value.
pub(super) fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// The schema of the values of an object with free keys.
pub(super) fn entries_of(schema: &Value) -> Option<&Value> {
    schema.get("additionalProperties").filter(|entries| {
        entries
            .as_object()
            .is_some_and(|entries| !entries.is_empty())
    })
}
