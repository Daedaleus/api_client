use super::*;

/// A contract with one request whose `200` has `schema`.
fn with_schema(schema: &Value) -> (Contract, ItemId) {
    let id = ItemId::new();
    let mut contract = Contract::default();
    let ok = ResponseContract {
        schema: Some(schema.clone()),
        other_formats: false,
    };
    let empty = ResponseContract::default();
    contract.requests.insert(
        id,
        RequestContract {
            name: "Pets".into(),
            responses: [("200".to_owned(), ok), ("4XX".to_owned(), empty)].into(),
        },
    );
    contract.definitions = json!({
        "#/Pet": {
            "type": "object",
            "required": ["id", "name"],
            "properties": {
                "id": { "type": "integer" },
                "name": { "type": "string" },
                "kind": { "enum": ["cat", "dog"] },
                "parent": { "$ref": "#/Pet", "nullable": true },
            },
        },
        "#/Loop": { "$ref": "#/Loop" },
    })
    .as_object()
    .cloned()
    .unwrap();
    (contract, id)
}

const NONE: [&str; 0] = [];

/// The findings of a body, as text.
fn findings(schema: &Value, body: &Value) -> Vec<String> {
    let (contract, id) = with_schema(schema);
    let found = contract.check(id, 200, body.to_string().as_bytes());
    found.unwrap().iter().map(ToString::to_string).collect()
}

fn pet() -> Value {
    json!({ "$ref": "#/Pet" })
}

#[test]
fn a_valid_body_has_no_findings() {
    let body = json!({ "id": 1.0, "name": "Tom", "kind": "cat", "parent": null });
    assert_eq!(findings(&pet(), &body), NONE);
}

#[test]
fn fields_are_compared_at_every_depth() {
    let body = json!({
        "id": "1",
        "kind": "cow",
        "secret note": true,
        "parent": { "id": 1.5, "name": null },
    });
    assert_eq!(
        findings(&pet(), &body),
        [
            "$.name: missing",
            "$.id: expected integer, got string",
            "$.kind: \"cow\" is not an allowed value",
            "$.parent.id: expected integer, got number",
            "$.parent.name: expected string, got null",
            "$['secret note']: field is not documented",
        ]
    );
}

#[test]
fn the_same_finding_in_a_list_is_counted() {
    let list = json!({ "type": "array", "items": pet() });
    let body = json!([
        { "id": 1, "name": "a" },
        { "id": 2, "name": "b", "ssn": 1 },
        { "id": 3, "name": "c", "ssn": 2 },
    ]);
    assert_eq!(
        findings(&list, &body),
        ["$[1].ssn: field is not documented (2×)"]
    );
}

#[test]
fn parts_and_alternatives_are_taken_together() {
    let schema = json!({
        "allOf": [pet(), { "properties": { "age": { "type": "integer" } } }],
    });
    let body = json!({ "id": 1, "name": "a", "age": "old" });
    assert_eq!(
        findings(&schema, &body),
        ["$.age: expected integer, got string"]
    );

    let either = json!({ "oneOf": [{ "type": "string" }, pet(), { "type": "null" }] });
    assert_eq!(findings(&either, &json!(null)), NONE);
    assert_eq!(findings(&either, &json!("x")), NONE);
    assert_eq!(findings(&either, &json!({ "id": 1, "name": "a" })), NONE);
    assert_eq!(findings(&either, &json!({ "id": 1 })).len(), 1);
}

#[test]
fn further_fields_depend_on_what_the_schema_says() {
    let body = json!({ "a": 1, "b": "x" });
    let with = |others: Value| json!({ "properties": { "a": {} }, "additionalProperties": others });
    assert_eq!(findings(&with(json!(true)), &body), NONE);
    assert_eq!(
        findings(&with(json!(false)), &body),
        ["$.b: field is not allowed"]
    );
    assert_eq!(
        findings(&with(json!({ "type": "integer" })), &body),
        ["$.b: expected integer, got string"]
    );
    // An object without described fields says nothing about them.
    assert_eq!(findings(&json!({ "type": "object" }), &body), NONE);
}

#[test]
fn types_may_be_a_list_or_follow_from_the_schema() {
    let schema = json!({ "type": ["string", "null"], "const": "a" });
    assert_eq!(
        findings(&schema, &json!(1)),
        ["$: expected string|null, got number"]
    );
    assert_eq!(
        findings(&schema, &json!("b")),
        ["$: \"b\" is not an allowed value"]
    );
    let list = json!({ "items": { "type": "boolean" } });
    assert_eq!(
        findings(&list, &json!({})),
        ["$: expected array, got object"]
    );
    let long = "x".repeat(100);
    let found = findings(&json!({ "enum": ["a"] }), &json!(long));
    assert!(found[0].contains('…') && found[0].len() < 100);
}

#[test]
fn a_schema_that_refers_to_itself_ends() {
    assert_eq!(
        findings(&json!({ "$ref": "#/Loop" }), &json!({ "a": 1 })),
        NONE
    );
}

#[test]
fn status_and_format_are_compared_too() {
    let (mut contract, id) = with_schema(&pet());
    let kinds = |contract: &Contract, status, body: &str| -> Vec<FindingKind> {
        let found = contract.check(id, status, body.as_bytes()).unwrap();
        found.into_iter().map(|finding| finding.kind).collect()
    };
    assert_eq!(
        kinds(&contract, 500, ""),
        [FindingKind::UndocumentedStatus(500)]
    );
    assert_eq!(kinds(&contract, 200, ""), [FindingKind::NoBody]);
    assert_eq!(kinds(&contract, 200, "<html>"), [FindingKind::NotJson]);
    // `4XX` says nothing about the body.
    assert_eq!(kinds(&contract, 404, "gone"), []);

    let request = contract.requests.get_mut(&id).unwrap();
    request.responses.get_mut("200").unwrap().other_formats = true;
    request
        .responses
        .insert("default".into(), ResponseContract::default());
    assert_eq!(kinds(&contract, 200, "<pet/>"), []);
    assert_eq!(kinds(&contract, 500, ""), []);

    assert_eq!(contract.check(ItemId::new(), 200, b""), None);
    contract.requests.insert(id, RequestContract::default());
    assert_eq!(contract.check(id, 200, b""), None);
}

#[test]
fn only_undocumented_fields_are_hints() {
    assert!(FindingKind::Undocumented.is_hint());
    assert!(!FindingKind::Forbidden.is_hint());
    for kind in [
        FindingKind::UndocumentedStatus(500),
        FindingKind::NoBody,
        FindingKind::NotJson,
    ] {
        assert!(!kind.is_hint() && !kind.to_string().is_empty());
    }
}

#[test]
fn reads_the_json_it_writes() {
    let (mut contract, id) = with_schema(&pet());
    let request = contract.requests.get_mut(&id).unwrap();
    request.responses.get_mut("200").unwrap().other_formats = true;
    assert_eq!(Contract::from_json(&contract.to_json()), Ok(contract));

    let read = |json: Value| Contract::from_json(json.as_object().unwrap());
    for damaged in [
        json!({}),
        json!({ "requests": { "x": {} }, "definitions": {} }),
        json!({ "requests": { (id.to_string()): 1 }, "definitions": {} }),
        json!({ "requests": { (id.to_string()): {} }, "definitions": {} }),
        json!({ "requests": {} }),
    ] {
        assert!(read(damaged.clone()).is_err(), "{damaged}");
    }
}

#[test]
fn requests_can_have_other_ids() {
    let (contract, id) = with_schema(&pet());
    let request = |key: &str, id| SourceRequest {
        key: key.into(),
        id,
        fingerprints: cdog_domain::source::Fingerprints::new(|_| String::new()),
    };
    let now = ItemId::new();
    let imported = [request("GET /a", id), request("GET /b", ItemId::new())];
    let moved = contract.moved(&imported, &[request("GET /a", now)]);
    assert_eq!(moved.requests.len(), 1);
    assert_eq!(moved.requests[&now], contract.requests[&id]);
    assert_eq!(moved.definitions, contract.definitions);
}

#[test]
fn null_in_an_optional_field_is_only_a_hint() {
    let body = json!({ "id": null, "name": "a", "kind": null, "parent": null });
    let (contract, id) = with_schema(&pet());
    let found = contract
        .check(id, 200, body.to_string().as_bytes())
        .unwrap();
    let shown: Vec<(String, bool)> = found
        .iter()
        .map(|finding| (finding.to_string(), finding.kind.is_hint()))
        .collect();
    assert_eq!(
        shown,
        [
            ("$.id: expected integer, got null".to_owned(), false),
            ("$.kind: null is not documented".to_owned(), true),
        ]
    );
}
