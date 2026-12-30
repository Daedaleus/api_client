use cdog_domain::collection::Request;
use serde_json::{Value, json};

use super::add;
use crate::openapi::schema::Document;

fn with(parameters: &Value) -> Request {
    let root = json!({});
    let mut request = Request::new("r".to_owned());
    request.url = "/a".to_owned();
    let parameters: Vec<&Value> = parameters.as_array().unwrap().iter().collect();
    add(&Document::new(&root), &parameters, &mut request);
    request
}

fn switched_off(request: &Request) -> Vec<(&str, &str)> {
    request
        .disabled_query
        .iter()
        .map(|param| (param.name.as_str(), param.value.as_str()))
        .collect()
}

#[test]
fn lists_keep_all_their_values() {
    let list = |name: &str, more: Value| {
        let mut parameter = json!({"name": name, "in": "query", "example": ["a", "b"]});
        let more = more.as_object().unwrap().clone();
        parameter.as_object_mut().unwrap().extend(more);
        parameter
    };
    let request = with(&json!([
        list("tag", json!({"required": true})),
        list("state", json!({})),
        list("csv", json!({"explode": false})),
        list("pipe", json!({"style": "pipeDelimited"})),
        list("space", json!({"style": "spaceDelimited"})),
        list("X-Ids", json!({"in": "header"})),
    ]));
    assert_eq!(request.url, "/a?tag={{tag}}");
    assert_eq!(request.variables[0].value, "a");
    assert_eq!(
        switched_off(&request),
        [
            ("tag", "b"),
            ("state", "a"),
            ("state", "b"),
            ("csv", "a,b"),
            ("pipe", "a|b"),
            ("space", "a b"),
        ]
    );
    assert_eq!(request.headers[0].value, "a,b");
}

#[test]
fn cookies_become_a_header() {
    let request = with(&json!([
        {"name": "session", "in": "cookie", "required": true, "example": "s1"},
        {"name": "theme", "in": "cookie", "schema": {"default": "dark"}},
        {"name": "lang", "in": "cookie", "example": "de"},
    ]));
    let headers: Vec<_> = request
        .headers
        .iter()
        .map(|header| (header.name.as_str(), header.value.as_str(), header.enabled))
        .collect();
    assert_eq!(
        headers,
        [
            ("Cookie", "session=s1", true),
            ("Cookie", "theme=dark; lang=de", false),
        ]
    );
}

#[test]
fn parameters_written_as_json_get_a_value() {
    let request = with(&json!([
        {"name": "filter", "in": "query", "content": {"application/json": {"schema":
            {"type": "object", "properties": {"min": {"type": "integer"}}}}}},
        {"name": "nothing", "in": "query"},
        {"in": "query"},
        {"name": "strange", "in": "elsewhere"},
    ]));
    assert_eq!(
        switched_off(&request),
        [("filter", r#"{"min":0}"#), ("nothing", "")]
    );
}
