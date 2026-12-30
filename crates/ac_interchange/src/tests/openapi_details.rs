use serde_json::json;

use super::docs;
use crate::openapi::schema::Document;

#[test]
fn parameters_and_fields_are_listed_with_their_limits() {
    let root = json!({"components": {"schemas": {
        "State": {"type": "string", "enum": ["open", "paid"], "description": "Where it is"},
        "Item": {"type": "object", "required": ["sku"], "properties": {
            "sku": {"type": "string", "pattern": "^a|b$"},
            "count": {"type": "integer", "minimum": 1, "maximum": 9, "default": 1}
        }}
    }}});
    let document = Document::new(&root);
    let parameters = [
        json!({"name": "id", "in": "path", "required": true, "description": "The\norder",
            "schema": {"type": "string", "format": "uuid"}}),
        json!({"name": "states", "in": "query", "schema": {"type": "array",
            "items": {"$ref": "#/components/schemas/State"}}}),
        json!({"name": "note", "in": "query", "schema": {"anyOf": [
            {"type": "string", "example": "a`b"}, {"type": "null"}]}}),
    ];
    let body = json!({"content": {"application/json": {"schema": {
        "type": "object", "required": ["items"], "properties": {
            "id": {"type": "string", "readOnly": true},
            "state": {"$ref": "#/components/schemas/State"},
            "items": {"type": "array", "items": {"$ref": "#/components/schemas/Item"}}
        }
    }}}});
    let text = docs(
        &document,
        &json!({"description": " Changes an order. "}),
        &parameters.iter().collect::<Vec<_>>(),
        Some(&body),
    );
    assert_eq!(
        text,
        r"Changes an order.

## Parameters

| Name | In | Type | Values | Description |
| --- | --- | --- | --- | --- |
| `id` \* | path | string (uuid) |  | The order |
| `states` | query | string[] | `open`, `paid` |  |
| `note` | query | string | e.g. `` a`b `` |  |

\* required

## Body

| Name | Type | Values | Description |
| --- | --- | --- | --- |
| `state` | string | `open`, `paid` | Where it is |
| `items` \* | object[] |  |  |
| `items[].sku` \* | string | pattern `^a\|b$` |  |
| `items[].count` | integer | default `1`; ≥ `1`; ≤ `9` |  |

\* required"
    );
}

#[test]
fn nothing_to_say_leaves_the_docs_empty() {
    let root = json!({});
    let body = json!({"content": {"text/plain": {}}});
    assert_eq!(
        docs(&Document::new(&root), &json!({}), &[], Some(&body)),
        ""
    );
}

#[test]
fn schemas_in_themselves_end() {
    let root = json!({"components": {"schemas": {"Node": {
        "type": "object", "properties": {"next": {"$ref": "#/components/schemas/Node"}}}}}});
    let body = json!({"content": {"application/json": {
        "schema": {"$ref": "#/components/schemas/Node"}}}});
    let text = docs(&Document::new(&root), &json!({}), &[], Some(&body));
    assert!(text.contains("`next.next.next.next`"));
    assert!(!text.contains("next.next.next.next.next"));
}
