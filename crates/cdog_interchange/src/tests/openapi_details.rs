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

#[test]
fn responses_are_listed_with_fields_and_headers() {
    let root = json!({"components": {
        "responses": {"Problem": {"description": "Wrong", "content": {"application/problem+json":
            {"schema": {"type": "object", "properties": {"title": {"type": "string"}}}}}}},
        "schemas": {"Order": {"type": "object", "properties": {
            "id": {"type": "integer", "readOnly": true},
            "secret": {"type": "string", "writeOnly": true},
            "state": {"enum": ["open", "paid"], "type": "string"}}}}
    }});
    let operation = json!({"responses": {
        "200": {"description": "The orders",
            "headers": {"X-Total": {"description": "How many", "schema": {"type": "integer"}}},
            "content": {"application/json": {"schema": {"type": "array",
                "items": {"$ref": "#/components/schemas/Order"}}}}},
        "202": {"content": {"application/pdf": {}}},
        "204": {"description": "None"},
        "400": {"$ref": "#/components/responses/Problem"},
        "404": {"$ref": "#/components/responses/Problem"}
    }});
    assert_eq!(
        docs(&Document::new(&root), &operation, &[], None),
        r"## Responses

| Status | Type | Description |
| --- | --- | --- |
| `200` | object[] | The orders |
| `202` | `application/pdf` |  |
| `204` |  | None |
| `400` | object | Wrong |
| `404` | object | Wrong |

### Fields of 200

| Name | Type | Values |
| --- | --- | --- |
| `[].id` | integer |  |
| `[].state` | string | `open`, `paid` |

### Fields of 400, 404

| Name | Type |
| --- | --- |
| `title` | string |

### Headers of 200

| Name | Type | Description |
| --- | --- | --- |
| `X-Total` | integer | How many |"
    );
}

#[test]
fn deprecated_parts_and_further_docs_are_marked() {
    let root = json!({});
    let operation = json!({
        "deprecated": true,
        "description": "Old.",
        "externalDocs": {"url": "https://docs.example/a", "description": "More"}
    });
    let parameter = json!({"name": "a", "in": "query", "deprecated": true, "description": "Gone soon",
        "schema": {"type": "string"}});
    let text = docs(&Document::new(&root), &operation, &[&parameter], None);
    assert!(text.starts_with("**Deprecated**\n\nOld.\n\n[More](<https://docs.example/a>)\n\n"));
    assert!(text.ends_with("| `a` | query | string | **Deprecated** Gone soon |"));
}

#[test]
fn alternatives_and_free_keys_are_listed() {
    let root = json!({"components": {"schemas": {
        "Card": {"type": "object", "properties": {"number": {"type": "string", "description": "Digits"}}},
        "Transfer": {"type": "object", "properties": {"iban": {"type": "string"}}}
    }}});
    let body = json!({"content": {"application/json": {"schema": {"type": "object", "properties": {
        "pay": {"oneOf": [{"$ref": "#/components/schemas/Card"},
                          {"$ref": "#/components/schemas/Transfer"}]},
        "maybe": {"anyOf": [{"$ref": "#/components/schemas/Card"}, {"type": "null"}]},
        "labels": {"type": "object", "additionalProperties": {"type": "string"}},
        "ref": {"$ref": "#/components/schemas/Card", "description": "Next to it"}
    }}}}});
    let text = docs(&Document::new(&root), &json!({}), &[], Some(&body));
    assert_eq!(
        text,
        r"## Body

| Name | Type | Description |
| --- | --- | --- |
| `pay` | Card or Transfer |  |
| `pay.number` | string | (Card) Digits |
| `pay.iban` | string | (Transfer) |
| `maybe` | object |  |
| `maybe.number` | string | Digits |
| `labels` | object |  |
| `labels.*` | string |  |
| `ref` | object | Next to it |
| `ref.number` | string | Digits |"
    );
}
