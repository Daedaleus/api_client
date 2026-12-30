use serde_json::json;

use crate::openapi::schema::{Direction, Document};

#[test]
fn objects_with_free_keys_show_an_entry() {
    let root = json!({});
    let document = Document::new(&root);
    let example = |schema| document.example(&schema, Direction::Request);
    assert_eq!(
        example(json!({"additionalProperties": {"type": "integer"}})),
        json!({"key": 0})
    );
    assert_eq!(
        example(json!({"type": "object", "additionalProperties": false})),
        json!({})
    );
}

#[test]
fn alternatives_keep_what_they_have_in_common() {
    let root = json!({"components": {"schemas": {
        "Nothing": {"type": "null"},
        "A": {"type": "object", "properties": {"a": {"type": "boolean"}}}}}});
    let document = Document::new(&root);
    let schema = json!({
        "properties": {"id": {"type": "integer"}},
        "anyOf": [{"$ref": "#/components/schemas/Nothing"}, {"$ref": "#/components/schemas/A"}],
        "discriminator": {"propertyName": "type"}
    });
    assert_eq!(
        document.example(&schema, Direction::Request),
        json!({"a": false, "id": 0, "type": "A"})
    );
}

#[test]
fn encoded_references_are_followed() {
    let root = json!({"components": {"schemas": {"Page[Order]": {"example": 7}}}});
    let document = Document::new(&root);
    let schema = json!({"$ref": "#/components/schemas/Page%5BOrder%5D"});
    assert_eq!(document.example(&schema, Direction::Request), 7);
}
