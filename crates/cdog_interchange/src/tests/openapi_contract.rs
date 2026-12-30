use serde_json::{Value, json};

use crate::contract::{Contract, RequestContract};
use crate::openapi::from_value;

/// The contract of a description with one operation.
fn contract(method: &str, responses: &Value) -> Contract {
    let root = json!({
        "openapi": "3.0.4",
        "paths": { "/pets": { (method): { "summary": "Pets", "responses": responses } } },
        "components": {
            "schemas": {
                "Pet": {
                    "type": "object",
                    "description": "left out",
                    "required": ["id", "password"],
                    "properties": {
                        "id": { "type": "integer", "example": 7 },
                        "password": { "type": "string", "writeOnly": true },
                        // A field with the name of a keyword.
                        "description": { "type": "string", "x-nullable": true },
                        "parent": { "$ref": "#/components/schemas/Pet" },
                    },
                },
            },
            "responses": { "Gone": { "description": "Gone" } },
        },
    });
    from_value(&root, None).unwrap().contract
}

fn only(contract: &Contract) -> &RequestContract {
    contract.requests.values().next().unwrap()
}

#[test]
fn keeps_what_is_checked_and_shared_schemas_once() {
    let list = json!({ "type": "array", "items": { "$ref": "#/components/schemas/Pet" } });
    let contract = contract(
        "get",
        &json!({
            "200": { "content": { "application/json": { "schema": list } } },
            "4xx": { "$ref": "#/components/responses/Gone" },
            "default": { "description": "Other" },
            "x-internal": {},
        }),
    );
    let request = only(&contract);
    assert_eq!(request.name, "Pets");
    let statuses: Vec<&String> = request.responses.keys().collect();
    assert_eq!(statuses, ["200", "4XX", "default"]);
    assert_eq!(request.responses["200"].schema, Some(list));
    assert_eq!(request.responses["4XX"].schema, None);
    assert_eq!(
        Value::Object(contract.definitions.clone()),
        json!({
            "#/components/schemas/Pet": {
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "integer" },
                    "description": { "type": "string", "nullable": true },
                    "parent": { "$ref": "#/components/schemas/Pet" },
                },
            },
        })
    );
}

#[test]
fn keeps_every_kind_of_nested_schema() {
    let schema = json!({
        "anyOf": [{ "type": "string" }, { "additionalProperties": { "type": "integer" } }],
        "additionalProperties": false,
    });
    let contract = contract(
        "get",
        &json!({ "200": { "content": {
            "application/json": { "schema": schema },
            "application/xml": {},
        } }, "201": { "content": { "application/json": { "schema": {
            "patternProperties": { "^x": {} }, "additionalProperties": false,
        } } } } }),
    );
    let request = only(&contract);
    assert_eq!(request.responses["200"].schema, Some(schema));
    assert!(request.responses["200"].other_formats);
    let by_pattern = &request.responses["201"];
    assert_eq!(
        by_pattern.schema,
        Some(json!({ "additionalProperties": true }))
    );
    assert!(!by_pattern.other_formats);
}

#[test]
fn a_response_to_head_has_no_body() {
    let responses = json!({ "200": { "content": {
        "application/json": { "schema": { "type": "string" } },
    } } });
    let contract = contract("head", &responses);
    assert_eq!(only(&contract).responses["200"].schema, None);
}

#[test]
fn no_content_means_no_body_whatever_is_described() {
    let described = json!({ "content": { "*/*": { "schema": { "type": "string" } } } });
    let contract = contract("post", &json!({ "200": described, "204": described }));
    let responses = &only(&contract).responses;
    assert!(responses["200"].schema.is_some());
    assert_eq!(responses["204"].schema, None);
}
