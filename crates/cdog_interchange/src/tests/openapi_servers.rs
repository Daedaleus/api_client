use serde_json::json;

use super::{environments, first};

#[test]
fn several_servers_become_environments() {
    let root = json!({"servers": [
        {"url": "https://api.example.com/v1/", "description": "Production."},
        {"url": "https://{stage}.example.com/v1", "description": "Test\nfor everyone",
         "variables": {"stage": {"default": "test", "enum": ["test", "int"]}}},
        {"url": "https://api.example.com/v1"},
        {"url": "http://localhost:8080/v1",
         "description": "The server you start on your own computer for development"},
        {"url": "https://eu.example.com", "description": "test"},
        {"url": "/v2"}
    ]});
    let found: Vec<(String, String)> = environments(&root, None)
        .into_iter()
        .map(|environment| {
            assert_eq!(environment.variables.len(), 1);
            assert_eq!(environment.variables[0].name, "baseUrl");
            (environment.name, environment.variables[0].value.clone())
        })
        .collect();
    let expected = [
        ("Production", "https://api.example.com/v1"),
        ("Test", "https://test.example.com/v1"),
        ("localhost:8080", "http://localhost:8080/v1"),
        ("test 2", "https://eu.example.com"),
        ("localhost", "http://localhost/v2"),
    ]
    .map(|(name, url)| (name.to_owned(), url.to_owned()));
    assert_eq!(found, expected);
    assert_eq!(first(&root, None).url, "https://api.example.com/v1");
}

#[test]
fn one_server_needs_no_environment() {
    let one = json!({"servers": [{"url": "https://a.example"}, {"url": "https://a.example/"}]});
    assert_eq!(environments(&one, None).len(), 0);
    assert_eq!(environments(&json!({}), None).len(), 0);
}
