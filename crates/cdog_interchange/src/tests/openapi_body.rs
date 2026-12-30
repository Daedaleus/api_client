use cdog_domain::collection::Body;
use serde_json::{Value, json};

use super::{more, of};
use crate::openapi::schema::Document;

fn root() -> Value {
    json!({"components": {"schemas": {
        "Payment": {
            "oneOf": [{"$ref": "#/components/schemas/Card"}, {"$ref": "#/components/schemas/Transfer"}],
            "discriminator": {"propertyName": "kind", "mapping": {"card": "#/components/schemas/Card"}}
        },
        "Card": {"type": "object", "properties": {
            "kind": {"type": "string"}, "number": {"type": "string", "example": "4111"}}},
        "Transfer": {"type": "object", "properties": {
            "kind": {"type": "string"}, "iban": {"type": "string", "example": "DE00"}}}
    }}})
}

/// Body, `Content-Type` header and further docs of a body with `content`.
fn body(content: &Value) -> (Body, Option<String>, String) {
    let root = root();
    let document = Document::new(&root);
    let body = json!({"content": content});
    let (converted, header) = of(&document, &body, "r", &mut Vec::new());
    let header = header.map(|header| {
        assert!(header.name.eq_ignore_ascii_case("Content-Type"));
        header.value
    });
    (converted, header, more(&document, &body))
}

#[test]
fn json_is_preferred_and_the_other_formats_are_named() {
    let (converted, header, docs) = body(&json!({
        "application/xml": {"example": "<a/>"},
        "application/json; charset=utf-8": {"example": 1},
        "application/x-protobuf": {}
    }));
    assert_eq!(converted, Body::Json("1".into()));
    assert_eq!(header, None);
    assert_eq!(
        docs,
        "Also accepted: `application/xml`, `application/x-protobuf`"
    );
}

#[test]
fn unusual_formats_get_their_content_type() {
    let patch = body(&json!({"application/merge-patch+json": {"example": {}}}));
    assert_eq!(patch.1.as_deref(), Some("application/merge-patch+json"));
    let xml = body(&json!({"application/xml": {"schema": {"type": "object"}}}));
    assert_eq!(xml.0, Body::Text(String::new()));
    assert_eq!(xml.1.as_deref(), Some("application/xml"));
    let image = body(&json!({"image/png": {}}));
    assert_eq!(image.0, Body::Binary(String::new()));
    assert_eq!(image.1.as_deref(), Some("image/png"));
    let any = body(&json!({"*/*": {"example": [1]}}));
    assert_eq!(any.0, Body::Json("[\n  1\n]".into()));
    assert_eq!(any.1, None);
    assert_eq!(body(&json!({"text/plain": {"example": "hi"}})).1, None);
    assert_eq!(body(&json!({})), (Body::None, None, String::new()));
}

#[test]
fn further_examples_go_into_the_docs() {
    let (converted, _, docs) = body(&json!({"application/json": {"examples": {
        "small": {"value": {"n": 1}},
        "big": {"summary": "A big\none", "value": {"n": 9}},
        "text": {"value": "```"}
    }}}));
    assert_eq!(converted, Body::Json("{\n  \"n\": 1\n}".into()));
    assert_eq!(
        docs,
        "## More body examples\n\n### A big one\n\n```json\n{\n  \"n\": 9\n}\n```\n\n\
         ### text\n\n~~~~json\n```\n~~~~"
    );
}

#[test]
fn variants_are_examples_marked_with_their_kind() {
    let (converted, _, docs) = body(&json!({"application/json": {
        "schema": {"$ref": "#/components/schemas/Payment"}}}));
    let Body::Json(json) = converted else {
        panic!("expected a JSON body");
    };
    let value: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value, json!({"kind": "card", "number": "4111"}));
    assert_eq!(
        docs,
        "## More body examples\n\n### Transfer\n\n```json\n{\n  \"kind\": \"Transfer\",\n  \
         \"iban\": \"DE00\"\n}\n```"
    );
}

#[test]
fn an_example_makes_built_ones_unnecessary() {
    let docs = body(&json!({"application/json": {
        "example": {}, "schema": {"$ref": "#/components/schemas/Payment"}}}))
    .2;
    assert_eq!(docs, "");
}

#[test]
fn forms_find_their_files() {
    let (converted, header, _) = body(&json!({"multipart/form-data": {"schema": {"properties": {
        "one": {"type": "string", "contentMediaType": "application/octet-stream"},
        "many": {"type": "array", "items": {"type": "string", "format": "binary"}},
        "id": {"readOnly": true},
        "note": {"type": "string", "example": "n"}
    }}}}));
    assert_eq!(header, None);
    let Body::Multipart(fields) = converted else {
        panic!("expected a multipart body");
    };
    let fields: Vec<_> = fields
        .iter()
        .map(|field| (field.name.as_str(), field.value.as_str(), field.file))
        .collect();
    assert_eq!(
        fields,
        [("one", "", true), ("many", "", true), ("note", "n", false)]
    );
}
