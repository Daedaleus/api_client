//! Example values built from schemas.

use serde_json::{Map, Value};

use super::schema::{
    Direction, Document, entries_of, given, is_null, properties, referenced_name, type_of,
};

/// How deep examples go; schemas may contain themselves.
const MAX_DEPTH: usize = 6;
/// The key shown for objects with free keys.
const ENTRY: &str = "key";

impl Document<'_> {
    /// An example of `schema`: the one it gives, else built from its type.
    pub(super) fn example(&self, schema: &Value, direction: Direction) -> Value {
        self.example_at(schema, direction, 0)
    }

    /// An example of `schema` as its alternative `option`.
    pub(super) fn variant_example(
        &self,
        schema: &Value,
        option: &Value,
        direction: Direction,
    ) -> Value {
        self.variant_at(self.resolve(schema), option, direction, 0)
    }

    fn example_at(&self, schema: &Value, direction: Direction, depth: usize) -> Value {
        let schema = self.resolve(schema);
        if let Some(value) = given(schema) {
            return value.clone();
        }
        if depth >= MAX_DEPTH {
            return Value::Null;
        }
        if let Some(parts) = schema.get("allOf").and_then(Value::as_array) {
            let mut merged = Map::new();
            for part in parts {
                match self.example_at(part, direction, depth + 1) {
                    Value::Object(object) => merged.extend(object),
                    // A value wrapped to add a description to it.
                    value if parts.len() == 1 => return value,
                    _ => {}
                }
            }
            merged.extend(self.object(schema, direction, depth));
            return Value::Object(merged);
        }
        for key in ["oneOf", "anyOf"] {
            if let Some(first) = schema
                .get(key)
                .and_then(Value::as_array)
                .and_then(|options| options.iter().find(|option| !is_null(self.resolve(option))))
            {
                return self.variant_at(schema, first, direction, depth);
            }
        }
        match type_of(schema) {
            Some("object") => Value::Object(self.object(schema, direction, depth)),
            Some("array") => Value::Array(
                schema
                    .get("items")
                    .map_or_default(|items| vec![self.example_at(items, direction, depth + 1)]),
            ),
            Some("string") => Value::String(string_example(schema).to_owned()),
            Some("integer" | "number") => schema
                .get("minimum")
                .filter(|minimum| minimum.is_number())
                .cloned()
                .unwrap_or_else(|| Value::from(0)),
            Some("boolean") => Value::Bool(false),
            _ => Value::Null,
        }
    }

    /// The alternative with what all have in common and the property that
    /// tells them apart.
    fn variant_at(
        &self,
        schema: &Value,
        option: &Value,
        direction: Direction,
        depth: usize,
    ) -> Value {
        let mut value = self.example_at(option, direction, depth + 1);
        if let Value::Object(object) = &mut value {
            for (name, common) in self.object(schema, direction, depth) {
                object.entry(name).or_insert(common);
            }
            if let Some((name, tag)) = discriminator(schema, option) {
                object.insert(name.to_owned(), Value::from(tag));
            }
        }
        value
    }

    fn object(&self, schema: &Value, direction: Direction, depth: usize) -> Map<String, Value> {
        let named = properties(schema)
            .filter(|(_, property)| !direction.leaves_out(self.resolve(property)))
            .map(|(name, property)| (name.as_str(), property));
        let entry = entries_of(schema).map(|entries| (ENTRY, entries));
        named
            .chain(entry)
            .map(|(name, property)| {
                let value = self.example_at(property, direction, depth + 1);
                (name.to_owned(), value)
            })
            .collect()
    }
}

/// Property and value that mark an object as `option`.
fn discriminator<'v>(schema: &'v Value, option: &'v Value) -> Option<(&'v str, &'v str)> {
    let discriminator = schema.get("discriminator")?;
    let name = discriminator.get("propertyName")?.as_str()?;
    let reference = option.get("$ref")?.as_str()?;
    let short = referenced_name(option)?;
    let mapped = discriminator
        .get("mapping")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .find(|(_, target)| {
            target
                .as_str()
                .is_some_and(|target| target == reference || target == short)
        })
        .map(|(tag, _)| tag.as_str());
    Some((name, mapped.unwrap_or(short)))
}

fn string_example(schema: &Value) -> &'static str {
    match schema.get("format").and_then(Value::as_str) {
        Some("date-time") => "2024-01-01T00:00:00Z",
        Some("date") => "2024-01-01",
        Some("uuid") => "00000000-0000-0000-0000-000000000000",
        Some("email") => "user@example.com",
        Some("uri" | "url") => "https://example.com",
        _ => "string",
    }
}

#[cfg(test)]
#[path = "../tests/openapi_example.rs"]
mod tests;
