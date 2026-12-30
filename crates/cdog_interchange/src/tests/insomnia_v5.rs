use cdog_domain::auth::Auth;
use cdog_domain::collection::{Body, Folder, FormField, Item, Request};
use cdog_domain::params::{PathParam, QueryParam};
use cdog_domain::protocol::HttpMethod;
use cdog_domain::transport::{Cookies, Redirects};

use crate::import::{ImportError, Imported, SkippedKind, import_collection};

const SHOP: &str = include_str!("fixtures/shop.insomnia5.yaml");

fn folder(item: &Item) -> &Folder {
    match item {
        Item::Folder(folder) => folder,
        Item::Request(request) => panic!("{} is a request", request.name),
    }
}

fn request(item: &Item) -> &Request {
    match item {
        Item::Request(request) => request,
        Item::Folder(folder) => panic!("{} is a folder", folder.name),
    }
}

fn collection(items: &str) -> Imported {
    let text = format!("type: collection.insomnia.rest/5.0\nname: x\ncollection: {items}\n");
    import_collection(&text).unwrap()
}

#[test]
fn folders_and_requests_are_taken_over_in_order() {
    let collection = import_collection(SHOP).unwrap().collection;
    assert_eq!(collection.name, "Tea shop");
    assert_eq!(collection.docs, "All about tea");
    assert_eq!(collection.scripts.pre_request, r#"console.log("before");"#);
    assert_eq!(
        collection.auth,
        Auth::Basic {
            username: "ada".into(),
            password: "{{password}}".into(),
        }
    );
    assert_eq!(collection.items.len(), 2);
    let orders = folder(&collection.items[0]);
    assert_eq!(
        (orders.name.as_str(), orders.docs.as_str()),
        ("Orders", "Group docs")
    );
    assert_eq!(orders.variables[0].name, "shop");
    assert_eq!(
        orders.auth,
        Auth::Bearer {
            token: "{{token}}".into()
        }
    );
    // Without sort keys the order in the file counts.
    assert_eq!(request(&orders.items[0]).name, "Get order");
    assert_eq!(request(&orders.items[1]).name, "Create order");
    let login = request(&collection.items[1]);
    assert_eq!(
        login.body,
        Body::Form(vec![FormField {
            name: "user".into(),
            value: "ada".into(),
            enabled: true,
        }])
    );
}

#[test]
fn requests_keep_parameters_scripts_and_settings() {
    let collection = import_collection(SHOP).unwrap().collection;
    let orders = folder(&collection.items[0]);
    let get = request(&orders.items[0]);
    assert_eq!(get.url, "{{baseUrl}}/orders/:id?full=true");
    assert_eq!(
        get.path_params,
        [PathParam {
            name: "id".into(),
            value: "{{order}}".into(),
        }]
    );
    assert_eq!(
        get.disabled_query,
        [QueryParam {
            name: "debug".into(),
            value: "1".into(),
        }]
    );
    assert_eq!(get.docs, "Request docs");
    assert_eq!(get.scripts.pre_request, "insomnia.environment.set('x', 1);");
    assert_eq!(get.scripts.post_response, "insomnia.test('ok', () => {});");
    assert_eq!(get.transport.redirects, Redirects::Stop);
    assert_eq!(get.transport.cookies, Cookies::Off);

    let create = request(&orders.items[1]);
    assert_eq!(create.method, HttpMethod::Post);
    assert_eq!(create.body, Body::Json(r#"{"tea": "{{tea}}"}"#.into()));
    assert_eq!(create.headers.len(), 1);
    assert_eq!(create.transport.redirects, Redirects::Inherit);
    assert_eq!(create.transport.cookies, Cookies::Inherit);
}

#[test]
fn environments_are_taken_over() {
    let imported = import_collection(SHOP).unwrap();
    let base: Vec<_> = imported
        .collection
        .variables
        .iter()
        .map(|v| (v.name.as_str(), v.value.as_str()))
        .collect();
    assert_eq!(
        base,
        [("baseUrl", "https://api.example.com"), ("retries", "3")]
    );
    let names: Vec<_> = imported
        .environments
        .iter()
        .map(|environment| environment.name.as_str())
        .collect();
    assert_eq!(names, ["Staging", "Production"]);
}

#[test]
fn what_has_no_counterpart_is_reported() {
    let skipped: Vec<_> = import_collection(SHOP)
        .unwrap()
        .skipped
        .into_iter()
        .map(|skipped| (skipped.item, skipped.what))
        .collect();
    let kind = |kind: &str| SkippedKind::RequestKind(kind.into());
    assert_eq!(
        skipped,
        [
            ("Orders".to_owned(), SkippedKind::Headers),
            ("Prices".to_owned(), kind("WebSocket")),
            ("Chat".to_owned(), kind("Socket.IO")),
            ("Stock".to_owned(), kind("gRPC")),
        ]
    );
}

#[test]
fn kinds_are_told_apart_without_ids() {
    let imported = collection(
        "[{name: a, url: 'https://x'}, {name: b, url: 'wss://x'}, \
          {name: c, url: 'ws://x', method: GET}, {name: d, protoFileId: p}, \
          {name: e, url: 'https://x', eventListeners: []}, {name: f, children: []}]",
    );
    let names: Vec<_> = imported
        .collection
        .items
        .iter()
        .map(|item| match item {
            Item::Folder(folder) => &folder.name,
            Item::Request(request) => &request.name,
        })
        .collect();
    assert_eq!(names, ["a", "c", "f"]);
    assert_eq!(imported.skipped.len(), 3);
}

#[test]
fn design_documents_have_requests_other_files_say_what_they_are() {
    let spec = "type: spec.insomnia.rest/5.0\nname: Design\ncollection:\n  - {name: a, url: u}\n\
                spec: {contents: {openapi: 3.0.0}}\n";
    let imported = import_collection(spec).unwrap();
    assert_eq!(imported.collection.name, "Design");
    assert_eq!(imported.collection.items.len(), 1);

    let empty = import_collection("type: collection.insomnia.rest/5.0\nname: x\n").unwrap();
    assert_eq!(empty.collection.items, []);
    assert_eq!(
        import_collection("type: environment.insomnia.rest/5.0\nname: x\n"),
        Err(ImportError::InsomniaKind("environment".into()))
    );
}
