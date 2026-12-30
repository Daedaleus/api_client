use cdog_domain::example::ResponseExample;
use serde_json::{Value, json};

use super::examples;
use crate::openapi::schema::Document;

fn of(responses: &Value) -> Vec<ResponseExample> {
    let root = json!({"components": {"schemas": {"Order": {
        "type": "object",
        "properties": {
            "id": {"type": "integer", "minimum": 1, "readOnly": true},
            "state": {"$ref": "#/components/schemas/State"},
            "secret": {"type": "string", "writeOnly": true}
        }
    }, "State": {"type": "string", "enum": ["open", "paid"]}}}});
    examples(&Document::new(&root), &json!({"responses": responses}))
}

#[test]
fn examples_are_taken_or_built_from_the_schema() {
    let order = json!({"$ref": "#/components/schemas/Order"});
    let all = of(&json!({
        "200": {"description": "An order\nwith details", "content": {"application/json": {"schema": order}}},
        "404": {"description": "", "content": {"application/problem+json": {"example": {"title": "gone"}}}},
        "4XX": {"description": "Wrong", "content": {"application/json": {"examples": {
            "name": {"value": {"field": "name"}},
            "price": {"summary": "Bad price", "value": "{\"field\": \"price\"}"},
            "elsewhere": {"externalValue": "https://x.example"}
        }}}},
        "204": {"description": "Nothing"},
        "default": {"description": "Else", "content": {"application/json": {"example": 1}}}
    }));
    let short: Vec<(&str, u16, &str)> = all
        .iter()
        .map(|example| {
            (
                example.name.as_str(),
                example.status.as_u16(),
                example.body.as_str(),
            )
        })
        .collect();
    assert_eq!(
        short,
        [
            ("An order", 200, "{\n  \"id\": 1,\n  \"state\": \"open\"\n}"),
            ("404", 404, "{\n  \"title\": \"gone\"\n}"),
            ("Wrong – name", 400, "{\n  \"field\": \"name\"\n}"),
            ("Wrong – Bad price", 400, "{\"field\": \"price\"}"),
        ]
    );
    assert_eq!(all[1].headers[0].value, "application/problem+json");
}

#[test]
fn any_content_is_json_and_files_are_left_out() {
    let all = of(&json!({
        "200": {"content": {"*/*": {"schema": {"type": "array", "items": {"type": "boolean"}}}}},
        "201": {"content": {"text/plain": {"example": "done"}, "image/png": {}}},
        "202": {"content": {"image/png": {"schema": {"type": "string"}}}}
    }));
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].headers[0].value, "application/json");
    assert_eq!(all[0].body, "[\n  false\n]");
    assert_eq!(all[1].body, "done");
}
