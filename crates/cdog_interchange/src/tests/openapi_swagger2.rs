use cdog_domain::auth::{Auth, OAuth2Grant};
use cdog_domain::collection::{Body, FormField, Item, MultipartField, Request};
use cdog_domain::environment::Variable;
use serde_json::{Value, json};
use url::Url;

use super::{server, to_openapi3};
use crate::import::{Imported, import_collection};

const PETS: &str = include_str!("fixtures/pets.swagger.yaml");

fn pets() -> Imported {
    import_collection(PETS).unwrap()
}

fn request(imported: &Imported, name: &str) -> Request {
    fn find(items: &[Item], name: &str) -> Option<Request> {
        items.iter().find_map(|item| match item {
            Item::Request(request) => (request.name == name).then(|| request.clone()),
            Item::Folder(folder) => find(&folder.items, name),
        })
    }
    find(&imported.collection.items, name).unwrap()
}

#[test]
fn server_folders_and_auth_are_taken_over() {
    let imported = pets();
    assert_eq!(imported.skipped, []);
    assert_eq!(imported.environments, []);
    let collection = &imported.collection;
    assert_eq!(collection.name, "Pets (Swagger 2)");
    assert_eq!(
        collection.variables,
        [Variable::plain("baseUrl", "https://pets.example.com/v2")]
    );
    assert!(matches!(collection.auth, Auth::Basic { .. }));
    let Item::Folder(folder) = &collection.items[0] else {
        panic!("expected a folder");
    };
    assert_eq!(folder.docs, "Everything about pets");
    let Auth::OAuth2(sign_in) = request(&imported, "Add a pet").auth else {
        panic!("expected OAuth 2");
    };
    assert_eq!(sign_in.grant, OAuth2Grant::AuthorizationCode);
    assert_eq!(sign_in.scope, "read");
    assert_eq!(sign_in.token_url, "https://auth.example.com/token");
    let Auth::OAuth2(machine) = request(&imported, "Add a photo").auth else {
        panic!("expected OAuth 2");
    };
    assert_eq!(machine.grant, OAuth2Grant::ClientCredentials);
}

#[test]
fn parameters_keep_their_type_and_values() {
    let list = request(&pets(), "List pets");
    assert_eq!(list.url, "{{baseUrl}}/pets?status={{status}}");
    assert_eq!(list.variables, [Variable::plain("status", "free")]);
    let off: Vec<_> = list
        .disabled_query
        .iter()
        .map(|param| (param.name.as_str(), param.value.as_str()))
        .collect();
    assert_eq!(off, [("limit", "20"), ("ids", "1|2")]);
    for expected in [
        "| `limit` | query | integer | default `20`; ≤ `100` |",
        "`free`, `sold`",
        "| `200` | object[] | The pets |",
        "### Fields of 200",
        "| `[].owner.email` | string (email) |",
        "### Headers of 200",
        "### Fields of 400",
    ] {
        assert!(list.docs.contains(expected), "{expected} in {}", list.docs);
    }
    let photo = request(&pets(), "Add a photo");
    assert_eq!(photo.variables, [Variable::plain("id", "7")]);
}

#[test]
fn bodies_and_forms_are_taken_over() {
    let imported = pets();
    let add = request(&imported, "Add a pet");
    let Body::Json(json) = &add.body else {
        panic!("expected a JSON body");
    };
    assert_eq!(
        serde_json::from_str::<Value>(json).unwrap(),
        json!({"name": "Rex", "kind": "dog", "owner": {"email": "user@example.com"}})
    );
    assert_eq!(add.examples[0].body, "{\n  \"id\": 7\n}");
    let field = |name: &str, value: &str, file| MultipartField {
        name: name.into(),
        value: value.into(),
        enabled: true,
        file,
    };
    let photo = request(&imported, "Add a photo");
    assert_eq!(
        photo.body,
        Body::Multipart(vec![
            field("photo", "", true),
            field("note", "string", false)
        ])
    );
    assert!(photo.docs.contains("Shown below it"));
    let login = request(&imported, "Log in");
    assert_eq!(
        login.body,
        Body::Form(vec![FormField {
            name: "user".into(),
            value: "alice".into(),
            enabled: true
        }])
    );
    assert_eq!(login.auth, Auth::None);
    let get = request(&imported, "Get the photo");
    assert!(get.docs.contains("| `200` | `image/png` | The photo |"));
}

#[test]
fn addresses_without_host_or_scheme() {
    let origin = Url::parse("http://intern.example/api/swagger.json").unwrap();
    let of = |root: Value| server(&root, Some(&origin));
    assert_eq!(
        of(json!({"host": "a.example"})).unwrap(),
        "http://a.example"
    );
    assert_eq!(of(json!({"basePath": "/v1"})).unwrap(), "/v1");
    assert_eq!(of(json!({})), None);
    assert_eq!(
        server(&json!({"host": "a.example", "schemes": ["http"]}), None).unwrap(),
        "http://a.example"
    );
    assert_eq!(
        server(&json!({"host": "a.example"}), None).unwrap(),
        "https://a.example"
    );
}

#[test]
fn odd_descriptions_do_not_stop_the_import() {
    let converted = to_openapi3(
        &json!({"swagger": "2.0",
            "securityDefinitions": {"odd": {"type": "oauth2"}, "key": {"type": "apiKey"}},
            "definitions": {"Any": true},
            "paths": {"/a": {"post": {"consumes": ["multipart/form-data"], "parameters": [
                {"in": "formData"},
                {"in": "query", "name": "s", "collectionFormat": "ssv"},
                {"in": "body", "name": "b", "x-example": 1}],
                "responses": {"200": {"schema": {"type": "file"}}}}}}}),
        None,
    );
    let post = &converted["paths"]["/a"]["post"];
    assert_eq!(post["parameters"][0]["style"], "spaceDelimited");
    assert_eq!(
        post["requestBody"]["content"]["application/json"]["example"],
        1
    );
    let content = post["responses"]["200"]["content"].as_object().unwrap();
    assert_eq!(
        content.keys().collect::<Vec<_>>(),
        ["application/octet-stream"]
    );
    assert_eq!(
        converted["components"]["securitySchemes"]["odd"]["type"],
        "oauth2"
    );
}
