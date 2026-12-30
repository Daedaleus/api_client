//! The methods a server offers, to choose one from: with a message to start
//! from, which has every field with an empty value.

use cdog_app::ports::GrpcMethod;
use prost_reflect::{FieldDescriptor, Kind, MessageDescriptor, MethodDescriptor};
use serde_json::{Map, Value, json};

use super::schema::Offer;

/// How deep messages in messages are written out.
const DEPTH: usize = 5;
const GOOGLE_TYPES: &str = "google.protobuf.";

/// The methods of the services in `offers`, in their order.
pub(super) fn list(offers: &[Offer]) -> Vec<GrpcMethod> {
    offers
        .iter()
        .flat_map(|offer| {
            offer
                .service
                .methods()
                .map(|method| (method, offer.from_server))
        })
        .map(|(method, from_server)| GrpcMethod {
            service: method.parent_service().full_name().to_owned(),
            name: method.name().to_owned(),
            takes_stream: method.is_client_streaming(),
            gives_stream: method.is_server_streaming(),
            from_server,
            example: example(&method),
        })
        .collect()
}

fn example(method: &MethodDescriptor) -> String {
    let message = message(&method.input(), &mut Vec::new());
    let value = if method.is_client_streaming() {
        Value::Array(vec![message])
    } else {
        message
    };
    format!("{value:#}")
}

/// `inside`: the messages around this one, which it must not start again.
fn message(descriptor: &MessageDescriptor, inside: &mut Vec<String>) -> Value {
    if let Some(value) = common_type(descriptor.full_name()) {
        return value;
    }
    inside.push(descriptor.full_name().to_owned());
    let mut fields = Map::new();
    for field in descriptor.fields() {
        // Of alternatives only one may be set.
        let other_choice = field.containing_oneof().is_some_and(|oneof| {
            let first = oneof.fields().next();
            first.is_some_and(|first| first.number() != field.number())
        });
        if !other_choice && let Some(value) = value(&field, inside) {
            fields.insert(field.json_name().to_owned(), value);
        }
    }
    inside.pop();
    Value::Object(fields)
}

/// `None` for a field that is better left out.
fn value(field: &FieldDescriptor, inside: &mut Vec<String>) -> Option<Value> {
    if field.is_map() {
        return Some(json!({}));
    }
    let one = match field.kind() {
        Kind::Message(inner) => {
            let name = inner.full_name();
            // Needs to name another type, which only the user can know.
            if name == "google.protobuf.Any"
                || inside.len() >= DEPTH
                || inside.iter().any(|outer| outer == name)
            {
                return None;
            }
            message(&inner, inside)
        }
        Kind::Enum(kind) => json!(kind.default_value().name()),
        Kind::Bool => json!(false),
        Kind::String | Kind::Bytes => json!(""),
        _ => json!(0),
    };
    Some(if field.is_list() { json!([one]) } else { one })
}

/// Google's types that have their own form in JSON.
fn common_type(full_name: &str) -> Option<Value> {
    Some(match full_name.strip_prefix(GOOGLE_TYPES)? {
        "Timestamp" => json!("1970-01-01T00:00:00Z"),
        "Duration" => json!("0s"),
        "FieldMask" | "StringValue" | "BytesValue" => json!(""),
        "BoolValue" => json!(false),
        "DoubleValue" | "FloatValue" | "Int32Value" | "Int64Value" | "UInt32Value"
        | "UInt64Value" => json!(0),
        "ListValue" => json!([]),
        "Value" => Value::Null,
        "Struct" | "Empty" => json!({}),
        _ => return None,
    })
}

#[cfg(test)]
#[path = "../tests/grpc_methods.rs"]
mod tests;
