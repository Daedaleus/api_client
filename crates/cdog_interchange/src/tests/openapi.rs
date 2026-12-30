use cdog_domain::collection::{Body, FormField, HeaderEntry, MultipartField, Request};
use cdog_domain::protocol::HttpMethod;

use super::*;
use crate::import::{ImportError, SkippedKind, import_collection};

const SHOP: &str = include_str!("fixtures/shop.openapi.yaml");

fn shop() -> Imported {
    import_collection(SHOP).unwrap()
}

fn requests(items: &[Item]) -> Vec<&Request> {
    items
        .iter()
        .filter_map(|item| match item {
            Item::Request(request) => Some(request),
            Item::Folder(_) => None,
        })
        .collect()
}

fn folder<'a>(collection: &'a Collection, name: &str) -> &'a Folder {
    collection
        .items
        .iter()
        .find_map(|item| match item {
            Item::Folder(folder) if folder.name == name => Some(folder),
            _ => None,
        })
        .unwrap()
}

fn find<'a>(items: &'a [Item], name: &str) -> &'a Request {
    requests(items)
        .into_iter()
        .find(|request| request.name == name)
        .unwrap()
}

#[test]
fn operations_are_grouped_by_tag_in_the_declared_order() {
    let collection = shop().collection;
    assert_eq!(collection.name, "Shop API");
    let names: Vec<_> = collection.items.iter().map(Item::name).collect();
    assert_eq!(
        names,
        [
            "products",
            "auth",
            "Statistics",
            "OAuth only",
            "POST /proto"
        ]
    );
    let products: Vec<_> = folder(&collection, "products")
        .items
        .iter()
        .map(Item::name)
        .collect();
    assert_eq!(
        products,
        [
            "List products",
            "createProduct",
            "Get a product",
            "Replace the image",
            "Upload raw data"
        ]
    );
}

#[test]
fn the_server_becomes_base_url_and_security_the_collection_auth() {
    let collection = shop().collection;
    assert_eq!(
        collection.variables,
        [Variable::plain("baseUrl", "https://eu.api.example.com/v1")]
    );
    assert_eq!(
        collection.auth,
        Auth::Bearer {
            token: "{{token}}".into()
        }
    );
}

#[test]
fn parameters_become_variables_and_headers() {
    let collection = shop().collection;
    let products = &folder(&collection, "products").items;
    let list = find(products, "List products");
    assert_eq!(list.method, HttpMethod::Get);
    assert_eq!(list.url, "{{baseUrl}}/products?q={{q}}");
    assert_eq!(list.variables, [Variable::plain("q", "tea")]);
    assert_eq!(
        list.headers,
        [HeaderEntry {
            name: "X-Request-Id".into(),
            value: String::new(),
            enabled: false
        }]
    );
    assert_eq!(list.auth, Auth::Inherit);

    let get = find(products, "Get a product");
    assert_eq!(get.url, "{{baseUrl}}/products/{{productId}}");
    assert_eq!(get.variables, [Variable::plain("productId", "42")]);
    // The operation's own parameter replaces the path item's.
    let raw = find(products, "Upload raw data");
    assert_eq!(raw.variables, [Variable::plain("productId", "")]);
    assert_eq!(raw.body, Body::Binary(String::new()));
}

#[test]
fn bodies_get_examples_from_their_schemas() {
    let collection = shop().collection;
    let products = &folder(&collection, "products").items;
    let Body::Json(json) = &find(products, "createProduct").body else {
        panic!("expected a JSON body");
    };
    let value: serde_json::Value = serde_json::from_str(json).unwrap();
    assert_eq!(
        value,
        serde_json::json!({
            "name": "Teapot",
            "price": 0,
            "tags": ["string"],
            "createdAt": "2024-01-01T00:00:00Z",
            "status": "draft"
        })
    );
    assert_eq!(
        find(products, "Replace the image").body,
        Body::Multipart(vec![
            MultipartField {
                name: "title".into(),
                value: "Teapot".into(),
                enabled: true,
                file: false
            },
            MultipartField {
                name: "image".into(),
                value: String::new(),
                enabled: true,
                file: true
            },
        ])
    );
    let login = find(&folder(&collection, "auth").items, "Log in");
    assert_eq!(
        login.body,
        Body::Form(vec![
            FormField {
                name: "user".into(),
                value: "alice".into(),
                enabled: true
            },
            FormField {
                name: "password".into(),
                value: "string".into(),
                enabled: true
            },
        ])
    );
    assert_eq!(login.auth, Auth::None);
}

#[test]
fn other_security_and_unknown_bodies() {
    let imported = shop();
    let stats = find(&imported.collection.items, "Statistics");
    assert_eq!(
        stats.auth,
        Auth::ApiKey {
            name: "X-API-Key".into(),
            value: "{{apiKey}}".into(),
            placement: cdog_domain::auth::KeyPlacement::Header,
        }
    );
    assert_eq!(
        find(&imported.collection.items, "OAuth only").auth,
        Auth::Inherit
    );
    assert_eq!(
        imported.skipped,
        [
            skipped("OAuth only", SkippedKind::Auth("oauth2".into())),
            skipped(
                "POST /proto",
                SkippedKind::Body("application/x-protobuf".into())
            ),
        ]
    );
}

#[test]
fn json_descriptions_3_1_and_odd_ones() {
    let imported = import_collection(
        r##"{"openapi": "3.1.0", "info": {}, "paths": {"/a": {"post": {
            "requestBody": {"content": {
                "application/json": {"examples": {"first": {"value": {"x": 1}}}}}},
            "security": [{"basic": []}]},
            "get": {"requestBody": {"content": {"text/plain": {"example": "hi"}}},
                    "parameters": [{"in": "query", "required": true, "name": "n",
                                    "schema": {"enum": ["a", "b"]}}]},
            "delete": {"requestBody": {"content": {"application/json": {}}}},
            "patch": {"requestBody": {"content": {"application/json": {"schema":
                {"type": ["null", "object"], "properties": {"self": {"$ref": "#/components/schemas/Loop"}}}}}}},
            "head": {"security": [{"key": []}]}}},
            "components": {"securitySchemes": {
                "basic": {"type": "http", "scheme": "basic"},
                "key": {"type": "apiKey", "in": "cookie", "name": "k"}},
              "schemas": {"Loop": {"type": "object", "properties": {"self": {"$ref": "#/components/schemas/Loop"}}}}}}"##,
    )
    .unwrap();
    let items = &imported.collection.items;
    assert_eq!(imported.collection.name, "OpenAPI");
    assert_eq!(
        imported.collection.variables,
        [Variable::plain("baseUrl", "http://localhost")]
    );
    let post = requests(items)[1];
    assert_eq!(post.body, Body::Json("{\n  \"x\": 1\n}".into()));
    assert_eq!(
        post.auth,
        Auth::Basic {
            username: "{{username}}".into(),
            password: "{{password}}".into()
        }
    );
    let get = requests(items)[0];
    assert_eq!(get.body, Body::Text("hi".into()));
    assert_eq!(get.variables, [Variable::plain("n", "a")]);
    assert_eq!(requests(items)[3].body, Body::Json(String::new()));
    assert!(matches!(&requests(items)[2].body, Body::Json(json) if json.contains("\"self\"")));
    assert_eq!(
        imported.skipped,
        [skipped(
            "HEAD /a",
            SkippedKind::Auth("apiKey in cookie".into())
        )]
    );

    // Nearly nothing in it, and the version as a number.
    assert_eq!(
        import_collection("swagger: 2.0\ninfo: {}")
            .unwrap()
            .collection
            .name,
        "OpenAPI"
    );
    assert_eq!(
        import_collection("openapi: 2.0\ninfo: {}"),
        Err(ImportError::Unknown)
    );
}

#[test]
fn client_credentials_flows_become_oauth2() {
    let imported = import_collection(
        r#"{"openapi": "3.0.3", "info": {"title": "T"}, "paths": {},
            "security": [{"oauth": ["read", "write"]}],
            "components": {"securitySchemes": {"oauth": {"type": "oauth2", "flows": {
                "clientCredentials": {"tokenUrl": "https://auth.example.com/token", "scopes": {}}}}}}}"#,
    )
    .unwrap();
    assert_eq!(
        imported.collection.auth,
        Auth::OAuth2(cdog_domain::auth::OAuth2 {
            token_url: "https://auth.example.com/token".into(),
            client_id: "{{clientId}}".into(),
            client_secret: "{{clientSecret}}".into(),
            scope: "read write".into(),
            ..Default::default()
        })
    );
    assert_eq!(imported.skipped.len(), 0);
}

#[test]
fn authorization_code_flows_become_oauth2_sign_ins() {
    let imported = import_collection(
        r#"{"openapi": "3.0.3", "info": {"title": "T"}, "paths": {},
            "security": [{"oauth": ["openid"]}],
            "components": {"securitySchemes": {"oauth": {"type": "oauth2", "flows": {
                "authorizationCode": {"authorizationUrl": "https://auth.example.com/authorize",
                    "tokenUrl": "https://auth.example.com/token", "scopes": {}}}}}}}"#,
    )
    .unwrap();
    assert_eq!(
        imported.collection.auth,
        Auth::OAuth2(cdog_domain::auth::OAuth2 {
            grant: cdog_domain::auth::OAuth2Grant::AuthorizationCode,
            token_url: "https://auth.example.com/token".into(),
            auth_url: "https://auth.example.com/authorize".into(),
            client_id: "{{clientId}}".into(),
            client_secret: "{{clientSecret}}".into(),
            scope: "openid".into(),
            ..Default::default()
        })
    );
}

#[test]
fn relative_servers_get_a_host_and_are_pointed_out() {
    let import = |servers: &str| {
        import_collection(&format!(
            r#"{{"openapi": "3.0.4", "info": {{"title": "Petstore"}}, "paths": {{}}, "servers": {servers}}}"#
        ))
        .unwrap()
    };
    let petstore = import(r#"[{"url": "/api/v3"}]"#);
    assert_eq!(
        petstore.collection.variables,
        [Variable::plain("baseUrl", "http://localhost/api/v3")]
    );
    assert_eq!(
        petstore.skipped,
        [skipped(
            "Petstore",
            SkippedKind::RelativeServer("/api/v3".into())
        )]
    );

    let root = import(r#"[{"url": "/"}]"#);
    assert_eq!(
        root.collection.variables,
        [Variable::plain("baseUrl", "http://localhost")]
    );
    let absolute = import(r#"[{"url": "https://api.example.com/v1/"}]"#);
    assert_eq!(
        absolute.collection.variables,
        [Variable::plain("baseUrl", "https://api.example.com/v1")]
    );
    assert_eq!(absolute.skipped.len(), 0);
}

#[test]
fn relative_servers_resolve_against_where_the_description_came_from() {
    let text = r#"{"openapi": "3.0.4", "info": {"title": "Petstore"}, "paths": {}, "servers": [{"url": "/api/v3"}]}"#;
    let origin = url::Url::parse("https://petstore3.swagger.io/api/v3/openapi.json").unwrap();
    let imported = crate::import::import_collection_from(text, Some(&origin)).unwrap();
    assert_eq!(
        imported.collection.variables,
        [Variable::plain(
            "baseUrl",
            "https://petstore3.swagger.io/api/v3"
        )]
    );
    assert_eq!(imported.skipped.len(), 0);

    // Relative to the folder of the description, too.
    let sibling = r#"{"openapi": "3.0.4", "info": {}, "paths": {}, "servers": [{"url": "v2/"}]}"#;
    let origin = url::Url::parse("https://example.com/docs/openapi.yaml").unwrap();
    let imported = crate::import::import_collection_from(sibling, Some(&origin)).unwrap();
    assert_eq!(
        imported.collection.variables,
        [Variable::plain("baseUrl", "https://example.com/docs/v2")]
    );
}

#[test]
fn descriptions_become_docs() {
    let imported = import_collection(
        r#"{"openapi": "3.0.3", "info": {"title": "T", "version": "1", "description": "API docs"},
            "paths": {"/a": {"get": {"summary": "Get A", "description": "Returns **A**."}}}}"#,
    )
    .unwrap();
    assert_eq!(imported.collection.docs, "API docs");
    let Item::Request(request) = &imported.collection.items[0] else {
        panic!("expected a request");
    };
    assert_eq!(request.name, "Get A");
    assert_eq!(request.docs, "Returns **A**.");
}

#[test]
fn servers_tags_and_what_is_left_out() {
    let imported = import_collection(
        r#"{"openapi": "3.1.0", "info": {"title": "T"},
            "servers": [{"url": "https://dev.example.com", "description": "DEV"},
                        {"url": "https://example.com", "description": "PROD"}],
            "tags": [{"name": "orders", "description": "All about orders"}],
            "webhooks": {"paid": {}},
            "paths": {"/a": {
                "get": {"tags": ["orders"], "servers": [{"url": "https://files.example.com/"}]},
                "put": {"tags": ["orders"], "servers": [{"url": "/files"}]},
                "post": {"tags": ["orders"], "servers": [{"url": "https://dev.example.com"}],
                    "parameters": [{"name": "content-type", "in": "header", "required": true}],
                    "requestBody": {"content": {"application/xml": {}}}}}}}"#,
    )
    .unwrap();
    let names: Vec<_> = imported.environments.iter().map(|e| &e.name).collect();
    assert_eq!(names, ["DEV", "PROD"]);
    let orders = folder(&imported.collection, "orders");
    assert_eq!(orders.docs, "All about orders");
    let urls: Vec<_> = requests(&orders.items).iter().map(|r| &r.url).collect();
    assert_eq!(
        urls,
        [
            "https://files.example.com/a",
            "{{baseUrl}}/a",
            "http://localhost/files/a"
        ]
    );
    // The description's own header is enough.
    assert_eq!(requests(&orders.items)[1].headers.len(), 1);
    assert_eq!(
        imported.skipped,
        [
            skipped("PUT /a", SkippedKind::RelativeServer("/files".into())),
            skipped("T", SkippedKind::ServerCalls(1)),
        ]
    );
}
