use super::*;
use crate::auth::{AwsSigV4, KeyPlacement, OAuth2};
use crate::collection::{Folder, FormField, GraphQl, HeaderEntry, MultipartField};
use crate::environment::Variable;
use crate::params::PathParam;
use crate::script::Scripts;

fn collection(items: Vec<Item>) -> Collection {
    Collection {
        id: ItemId::new(),
        name: "Shop".into(),
        items,
        variables: Vec::new(),
        auth: Auth::Inherit,
        certificate_check: crate::tls::CertificateCheck::default(),
        transport: crate::transport::TransportSettings::default(),
        scripts: Scripts::default(),
        docs: String::new(),
    }
}

fn folder(items: Vec<Item>) -> Folder {
    Folder {
        id: ItemId::new(),
        name: "Folder".into(),
        items,
        variables: Vec::new(),
        auth: Auth::Inherit,
        certificate_check: crate::tls::CertificateCheck::default(),
        transport: crate::transport::TransportSettings::default(),
        scripts: Scripts::default(),
        docs: String::new(),
    }
}

fn request(url: &str) -> Request {
    let mut request = Request::new("Request");
    request.url = url.into();
    request
}

/// The names a single request at the top of a collection uses.
fn names(request: Request) -> Vec<String> {
    variable_uses(&collection(vec![Item::Request(request)]), &[])
        .into_keys()
        .collect()
}

#[test]
fn every_part_that_is_sent_counts() {
    let mut sent = request("{{url}}/items/:id?{{query}}");
    sent.path_params = vec![
        PathParam {
            name: "id".into(),
            value: "{{id}}".into(),
        },
        PathParam {
            name: "gone".into(),
            value: "{{unused}}".into(),
        },
    ];
    let header = |name: &str, enabled| HeaderEntry {
        name: "X".into(),
        value: format!("{{{{{name}}}}}"),
        enabled,
    };
    sent.headers = vec![header("header", true), header("off", false)];
    sent.body = Body::Json("{ \"a\": \"{{ json }}\" }".into());
    assert_eq!(names(sent), ["header", "id", "json", "query", "url"]);
}

#[test]
fn every_kind_of_body_counts() {
    let with = |body| {
        let mut request = request("");
        request.body = body;
        names(request)
    };
    assert_eq!(with(Body::None), [""; 0]);
    assert_eq!(with(Body::Text("{{a}}".into())), ["a"]);
    assert_eq!(with(Body::Binary("{{file}}".into())), ["file"]);
    let field = |value: &str, enabled| FormField {
        name: "{{name}}".into(),
        value: value.into(),
        enabled,
    };
    assert_eq!(
        with(Body::Form(vec![
            field("{{b}}", true),
            field("{{off}}", false)
        ])),
        ["b", "name"]
    );
    assert_eq!(
        with(Body::Multipart(vec![MultipartField {
            name: "part".into(),
            value: "{{c}}".into(),
            enabled: true,
            file: false,
        }])),
        ["c"]
    );
    assert_eq!(
        with(Body::GraphQl(GraphQl {
            query: "{{q}}".into(),
            variables: "{{v}}".into(),
            operation: "{{o}}".into(),
        })),
        ["o", "q", "v"]
    );
}

#[test]
fn every_kind_of_auth_counts() {
    let with = |auth| {
        let mut request = request("");
        request.auth = auth;
        names(request)
    };
    let (username, password) = ("{{user}}".to_owned(), "{{password}}".to_owned());
    assert_eq!(
        with(Auth::Basic {
            username: username.clone(),
            password: password.clone()
        }),
        ["password", "user"]
    );
    assert_eq!(
        with(Auth::Digest { username, password }),
        ["password", "user"]
    );
    assert_eq!(
        with(Auth::Bearer {
            token: "{{token}}".into()
        }),
        ["token"]
    );
    assert_eq!(
        with(Auth::ApiKey {
            name: "X-Key".into(),
            value: "{{key}}".into(),
            placement: KeyPlacement::Header,
        }),
        ["key"]
    );
    assert_eq!(
        with(Auth::OAuth2(OAuth2 {
            token_url: "{{tokenUrl}}".into(),
            client_id: "{{client}}".into(),
            ..OAuth2::default()
        })),
        ["client", "tokenUrl"]
    );
    assert_eq!(
        with(Auth::AwsSigV4(AwsSigV4 {
            region: "{{region}}".into(),
            ..AwsSigV4::default()
        })),
        ["region"]
    );
    assert_eq!(with(Auth::None), [""; 0]);
}

#[test]
fn inherited_auth_counts_for_each_request_and_inner_definitions_do_not() {
    let first = request("{{base}}/{{inner}}/{{own}}");
    let mut second = request("{{own}}");
    second.variables = vec![Variable::plain("own", "1")];
    let (first_id, second_id) = (first.id, second.id);
    let mut around = folder(vec![Item::Request(first), Item::Request(second)]);
    around.variables = vec![
        Variable::plain("inner", "x"),
        Variable {
            enabled: false,
            ..Variable::plain("base", "off")
        },
    ];
    let mut collection = collection(vec![Item::Folder(around)]);
    collection.auth = Auth::Bearer {
        token: "{{token}}".into(),
    };
    let uses = variable_uses(&collection, &[]);
    assert_eq!(uses["token"], [first_id, second_id]);
    assert_eq!(uses["base"], [first_id]);
    assert_eq!(uses["own"], [first_id]);
    assert!(!uses.contains_key("inner"));
}

#[test]
fn what_scripts_set_is_not_expected_from_an_environment() {
    let mut login = request("{{a}}{{b}}{{c}}{{d}}{{e}}{{open}}");
    login.scripts.post_response = "env.set('a', 1); map.set(key, 2); x.set('open".into();
    let mut around = folder(vec![Item::Request(login)]);
    around.scripts.pre_request = "pm.environment.set( \"b\", 2)".into();
    let mut collection = collection(vec![Item::Folder(around)]);
    collection.scripts.pre_request = "env.set(`c`, 3)".into();
    let uses = variable_uses(&collection, &["env.set('d', 4)".into()]);
    assert_eq!(uses.into_keys().collect::<Vec<_>>(), ["e", "open"]);
}

#[test]
fn dynamic_values_are_not_expected_from_an_environment() {
    let mut request = Request::new("Create");
    request.url = "{{host}}/{{$uuid}}".into();
    let uses = variable_uses(&collection(vec![Item::Request(request)]), &[]);
    assert_eq!(uses.keys().collect::<Vec<_>>(), ["host"]);
}
