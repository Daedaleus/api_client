use cdog_domain::auth::{Auth, OAuth2, OAuth2Grant};
use cdog_domain::collection::Item;
use serde_json::{Value, json};
use url::Url;

use crate::import::{Imported, SkippedKind, import_collection, import_collection_from};

/// A description with this security scheme, which every operation needs
/// with the scopes given.
fn description(scheme: &Value, scopes: &[&str]) -> Value {
    let paths: serde_json::Map<String, Value> = scopes
        .iter()
        .enumerate()
        .map(|(index, scope)| {
            let scopes: Vec<&str> = scope.split_whitespace().collect();
            let operation =
                json!({"summary": format!("r{index}"), "security": [{"login": scopes}]});
            (format!("/r{index}"), json!({"get": operation}))
        })
        .collect();
    json!({
        "openapi": "3.0.1", "info": {"title": "Shop"},
        "servers": [{"url": "https://api.example.com/v1"}],
        "paths": paths, "components": {"securitySchemes": {"login": scheme}}
    })
}

fn import(scheme: &Value, scopes: &[&str]) -> Imported {
    import_collection(&description(scheme, scopes).to_string()).unwrap()
}

fn oauth(scheme: &Value) -> (OAuth2, Vec<SkippedKind>) {
    let imported = import(scheme, &["read write", "read write"]);
    let Auth::OAuth2(oauth) = imported.collection.auth else {
        panic!("no OAuth 2: {:?}", imported.collection.auth);
    };
    let notes = imported.skipped.into_iter().map(|note| note.what);
    (oauth, notes.collect())
}

fn flows(flows: &Value) -> Value {
    json!({"type": "oauth2", "flows": flows})
}

#[test]
fn the_implicit_flow_becomes_a_sign_in_with_a_guessed_token_url() {
    let realm = "https://login.example.com/realms/shop/protocol/openid-connect";
    let (oauth, notes) = oauth(&flows(&json!({
        "implicit": {"authorizationUrl": format!("{realm}/auth"), "scopes": {}}
    })));
    assert_eq!(oauth.grant, OAuth2Grant::AuthorizationCode);
    assert_eq!(oauth.auth_url, format!("{realm}/auth"));
    assert_eq!(oauth.token_url, format!("{realm}/token"));
    assert_eq!(oauth.scope, "read write");
    // Once, not for every operation.
    assert_eq!(notes, [SkippedKind::TokenUrl(format!("{realm}/token"))]);
}

#[test]
fn an_unusual_sign_in_url_leaves_the_token_url_to_the_user() {
    let (oauth, notes) = oauth(&flows(&json!({
        "implicit": {"authorizationUrl": "https://login.example.com/dialog"}
    })));
    assert_eq!(oauth.token_url, "");
    assert_eq!(notes, [SkippedKind::TokenUrl(String::new())]);
}

#[test]
fn the_password_flow_keeps_its_relative_token_url_below_the_server() {
    let (oauth, notes) = oauth(&flows(
        &json!({"password": {"tokenUrl": "token", "scopes": {}}}),
    ));
    assert_eq!(oauth.grant, OAuth2Grant::Password);
    assert_eq!(oauth.token_url, "{{baseUrl}}/token");
    assert_eq!(oauth.username, "{{username}}");
    assert_eq!(oauth.password, "{{password}}");
    assert_eq!(notes, []);
    // Beside the server's path: the address itself.
    let (oauth, _) = self::oauth(&flows(&json!({"password": {"tokenUrl": "/login"}})));
    assert_eq!(oauth.token_url, "https://api.example.com/login");
}

#[test]
fn without_a_server_addresses_belong_to_where_the_description_is() {
    let mut description = description(&flows(&json!({"password": {"tokenUrl": "token"}})), &["a"]);
    description.as_object_mut().unwrap().remove("servers");
    let origin = Url::parse("https://api.example.com/openapi.json").unwrap();
    let imported = import_collection_from(&description.to_string(), Some(&origin)).unwrap();
    assert_eq!(
        imported.collection.variables[0].value,
        "https://api.example.com"
    );
    assert_eq!(imported.skipped, []);
}

#[test]
fn openid_connect_names_where_its_addresses_are() {
    let url = "https://login.example.com/.well-known/openid-configuration";
    let (oauth, notes) = oauth(&json!({"type": "openIdConnect", "openIdConnectUrl": url}));
    assert_eq!(oauth.grant, OAuth2Grant::AuthorizationCode);
    assert_eq!(oauth.scope, "openid read write");
    assert_eq!(notes, [SkippedKind::OpenIdConnect(url.into())]);
}

#[test]
fn different_scopes_do_not_keep_the_login_from_the_collection() {
    let scheme = flows(&json!({"clientCredentials": {"tokenUrl": "https://x.example/token"}}));
    let imported = import(&scheme, &["read", "write", "read", "admin", "write read"]);
    let Auth::OAuth2(shared) = &imported.collection.auth else {
        panic!("not shared");
    };
    assert_eq!(shared.scope, "read");
    let scopes: Vec<Option<&str>> = imported
        .collection
        .items
        .iter()
        .map(|item| match item {
            Item::Request(request) => &request.auth,
            Item::Folder(_) => panic!("no tags, no folders"),
        })
        .map(|auth| match auth {
            Auth::OAuth2(oauth) => Some(oauth.scope.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        scopes,
        [None, Some("write"), None, Some("admin"), Some("write read")]
    );
}

#[test]
fn a_known_scheme_is_used_instead_of_an_unknown_one() {
    let text = json!({
        "openapi": "3.0.1", "info": {"title": "Shop"},
        "security": [{"session": [], "basic": []}], "paths": {},
        "components": {"securitySchemes": {
            "session": {"type": "apiKey", "in": "cookie", "name": "s"},
            "basic": {"type": "http", "scheme": "Digest"}
        }}
    });
    let imported = import_collection(&text.to_string()).unwrap();
    assert!(matches!(imported.collection.auth, Auth::Digest { .. }));
    assert_eq!(imported.skipped, []);
}

#[test]
fn a_scheme_without_counterpart_is_reported_even_if_only_declared() {
    let text = json!({
        "openapi": "3.0.1", "info": {"title": "Shop"}, "paths": {},
        "components": {"securitySchemes": {"tls": {"type": "mutualTLS"}}}
    });
    let imported = import_collection(&text.to_string()).unwrap();
    assert_eq!(imported.collection.auth, Auth::Inherit);
    assert_eq!(
        imported.skipped[0].what,
        SkippedKind::Auth("mutualTLS".into())
    );
}

/// The request of `GET /a?page=…` with this `security`, and what was reported.
fn needing(security: &Value) -> (cdog_domain::collection::Request, Vec<SkippedKind>) {
    let root = json!({
        "openapi": "3.0.1", "info": {"title": "Shop"},
        "security": security,
        "paths": {"/a": {"get": {"parameters": [
            {"name": "page", "in": "query", "required": true},
            {"name": "x-app", "in": "header"},
            {"name": "sig", "in": "query"}
        ]}}},
        "components": {"securitySchemes": {
            "app id": {"type": "apiKey", "in": "header", "name": "X-App"},
            "signature": {"type": "apiKey", "in": "query", "name": "sig"},
            "session": {"type": "apiKey", "in": "cookie", "name": "sid"},
            "login": {"type": "http", "scheme": "bearer"},
            "certificate": {"type": "mutualTLS"}
        }}
    });
    let imported = import_collection(&root.to_string()).unwrap();
    let Item::Request(mut request) = imported.collection.items[0].clone() else {
        panic!("expected a request");
    };
    request.auth = imported.collection.auth;
    let notes = imported.skipped.into_iter().map(|note| note.what);
    (request, notes.collect())
}

#[test]
fn api_keys_needed_with_a_login_are_added_to_the_request() {
    let (request, notes) = needing(&json!([{"app id": [], "login": [], "signature": []}]));
    assert!(matches!(request.auth, Auth::Bearer { .. }));
    assert_eq!(request.headers.len(), 1, "not listed twice");
    assert_eq!(request.headers[0].name, "X-App");
    assert_eq!(request.headers[0].value, "{{app_id}}");
    assert!(request.headers[0].enabled);
    assert!(request.url.ends_with("/a?page={{page}}&sig={{signature}}"));
    assert_eq!(request.disabled_query, []);
    assert_eq!(notes, []);
}

#[test]
fn further_logins_without_a_place_are_pointed_out() {
    let (request, notes) = needing(&json!([{"login": [], "certificate": [], "session": []}]));
    assert!(matches!(request.auth, Auth::Bearer { .. }));
    let further = |name: &str| SkippedKind::FurtherLogin(name.into());
    assert_eq!(notes.len(), 2);
    assert!(notes.contains(&further("certificate")) && notes.contains(&further("session")));
}

#[test]
fn alternatives_are_not_needed_at_the_same_time() {
    let security = json!([{"certificate": []}, {"app id": []}, {"login": []}]);
    let (request, notes) = needing(&security);
    assert!(matches!(request.auth, Auth::ApiKey { value, .. } if value == "{{app_id}}"));
    assert_eq!(request.headers.len(), 1);
    assert!(!request.headers[0].enabled, "only the listed parameter");
    assert_eq!(notes, []);
}
