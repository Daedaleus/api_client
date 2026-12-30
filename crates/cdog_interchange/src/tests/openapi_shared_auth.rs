use cdog_domain::auth::Auth;
use cdog_domain::collection::{Collection, Item};

use crate::import::import_collection;

/// A description with the schemes `basic` and `bearer` and these paths.
fn import(paths: &str) -> Collection {
    let text = format!(
        r#"{{"openapi": "3.0.4", "info": {{"title": "Shop"}}, "paths": {{{paths}}},
        "components": {{"securitySchemes": {{
            "strange": {{"type": "mutualTLS"}},
            "basic": {{"type": "http", "scheme": "basic"}},
            "bearer": {{"type": "http", "scheme": "bearer"}}}}}}}}"#
    );
    import_collection(&text).unwrap().collection
}

fn get(path: &str, tag: &str, security: &str) -> String {
    let security = if security.is_empty() {
        String::new()
    } else {
        format!(r#", "security": {security}"#)
    };
    format!(r#""/{path}": {{"get": {{"summary": "{path}", "tags": ["{tag}"]{security}}}}}"#)
}

fn basic() -> Auth {
    Auth::Basic {
        username: "{{username}}".into(),
        password: "{{password}}".into(),
    }
}

fn bearer() -> Auth {
    Auth::Bearer {
        token: "{{token}}".into(),
    }
}

/// The folder's auth and that of its requests.
fn folder(collection: &Collection, name: &str) -> (Auth, Vec<Auth>) {
    collection
        .items
        .iter()
        .find_map(|item| match item {
            Item::Folder(folder) if folder.name == name => Some((
                folder.auth.clone(),
                folder
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Request(request) => Some(request.auth.clone()),
                        Item::Folder(_) => None,
                    })
                    .collect(),
            )),
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_auth_most_operations_name_goes_to_the_collection() {
    let collection = import(
        &[
            get("a", "one", r#"[{"basic": []}]"#),
            get("b", "one", r#"[{"basic": []}]"#),
            get("open", "one", ""),
            get("c", "two", r#"[{"bearer": []}]"#),
            get("d", "three", r#"[{"basic": []}]"#),
        ]
        .join(","),
    );
    assert_eq!(collection.auth, basic());
    assert_eq!(
        folder(&collection, "one"),
        (
            Auth::Inherit,
            vec![Auth::Inherit, Auth::Inherit, Auth::None]
        ),
        "an open operation does not get the collection's auth"
    );
    assert_eq!(folder(&collection, "two"), (bearer(), vec![Auth::Inherit]));
    assert_eq!(
        folder(&collection, "three"),
        (Auth::Inherit, vec![Auth::Inherit])
    );
}

#[test]
fn auth_only_some_operations_need_stays_at_their_folder() {
    let collection = import(
        &[
            get("a", "open", ""),
            get("b", "open", ""),
            get("c", "open", ""),
            get("d", "admin", r#"[{"basic": []}]"#),
        ]
        .join(","),
    );
    assert_eq!(collection.auth, Auth::Inherit);
    assert_eq!(folder(&collection, "admin"), (basic(), vec![Auth::Inherit]));
    assert_eq!(folder(&collection, "open").0, Auth::Inherit);
}

#[test]
fn a_scheme_that_is_only_declared_becomes_the_collections_auth() {
    let collection = import(&get("a", "one", ""));
    assert_eq!(collection.auth, basic(), "the first one that is supported");
    assert_eq!(
        folder(&collection, "one"),
        (Auth::Inherit, vec![Auth::Inherit])
    );
    let explicit = import(&get("a", "one", "[]"));
    assert_eq!(explicit.auth, Auth::Inherit, "it says that it needs none");
}

#[test]
fn optional_security_takes_the_scheme_not_the_empty_alternative() {
    let collection = import(&get("a", "one", r#"[{}, {"bearer": []}]"#));
    assert_eq!(collection.auth, bearer());
}
