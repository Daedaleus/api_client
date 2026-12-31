use cdog_domain::auth::{Auth, KeyPlacement, OAuth2};
use cdog_domain::collection::{
    Body, Collection, Folder, FormField, GraphQl, HeaderEntry, Item, ItemId, MultipartField,
    Request,
};
use cdog_domain::environment::{Environment, Variable};
use cdog_domain::params::PathParam;
use cdog_domain::script::Scripts;
use cdog_domain::tls::CertificateCheck;
use cdog_domain::transport::{Redirects, TransportSettings};
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

use super::code::env_name;
use super::*;
use crate::import::SkippedKind;

fn secret(name: &str, value: &str) -> Variable {
    Variable {
        secret: true,
        ..Variable::plain(name, value)
    }
}

fn empty(name: &str, items: Vec<Item>) -> Collection {
    Collection {
        id: ItemId::new(),
        name: name.into(),
        items,
        variables: Vec::new(),
        auth: Auth::Inherit,
        certificate_check: CertificateCheck::Inherit,
        transport: TransportSettings::default(),
        scripts: Scripts::default(),
        docs: String::new(),
    }
}

fn login() -> Request {
    let mut login = Request::new("Login");
    login.method = "POST".parse().unwrap();
    login.url = "{{baseUrl}}/users/:id?verbose=1".into();
    login.path_params = vec![PathParam {
        name: "id".into(),
        value: "{{userId}}".into(),
    }];
    login.headers = vec![
        HeaderEntry {
            name: "X-Old".into(),
            value: "1".into(),
            enabled: false,
        },
        HeaderEntry {
            name: "X-Client".into(),
            value: "e2e".into(),
            enabled: true,
        },
    ];
    login.body = Body::Json(r#"{"user": "{{user}}"}"#.into());
    login.variables = vec![Variable::plain("user", "ada")];
    login.scripts = Scripts {
        pre_request: "req.setHeader('X-Trace', '1');".into(),
        post_response: "test('ok', () => {\n  expect(res.status).toBe(200);\n});\nenv.set('token', res.json().token);".into(),
    };
    login.transport = TransportSettings {
        redirects: Redirects::Stop,
        timeout_seconds: Some(5),
        ..TransportSettings::default()
    };
    login
}

fn sample() -> Collection {
    let mut upload = Request::new("Upload");
    upload.body = Body::Multipart(vec![
        MultipartField {
            name: "title".into(),
            value: "Me".into(),
            enabled: true,
            file: false,
        },
        MultipartField {
            name: "image".into(),
            value: "img/me.png".into(),
            enabled: true,
            file: true,
        },
    ]);
    upload.auth = Auth::ApiKey {
        name: "X-Key".into(),
        value: "{{apiKey}}".into(),
        placement: KeyPlacement::Query,
    };
    upload.scripts.pre_request = "pm.variables.set('a', 1); // */".into();
    let mut form = Request::new("Form");
    form.body = Body::Form(vec![FormField {
        name: "user".into(),
        value: "ada".into(),
        enabled: true,
    }]);
    let mut file = Request::new("File");
    file.body = Body::Binary("data.bin".into());
    let mut graphql = Request::new("Graph");
    graphql.body = Body::GraphQl(GraphQl {
        query: "{ tea }".into(),
        variables: "{}".into(),
        operation: "Tea".into(),
    });
    file.auth = Auth::Basic {
        username: "ada".into(),
        password: "{{password}}".into(),
    };
    let mut text = Request::new("Text");
    text.body = Body::Text("hello".into());
    text.auth = Auth::OAuth2(OAuth2::default());

    let folder = Folder {
        id: ItemId::new(),
        name: "Users".into(),
        items: vec![Item::Request(login()), Item::Request(upload)],
        variables: vec![Variable::plain("shop", "main")],
        auth: Auth::Inherit,
        certificate_check: CertificateCheck::Off,
        transport: TransportSettings::default(),
        scripts: Scripts {
            pre_request: "log('folder');".into(),
            post_response: String::new(),
        },
        docs: String::new(),
    };
    let mut collection = empty(
        "Tea \"shop\"",
        vec![
            Item::Folder(folder),
            Item::Request(form),
            Item::Request(file),
            Item::Request(text),
            Item::Request(graphql),
        ],
    );
    collection.variables = vec![
        Variable::plain("baseUrl", "https://api.example.com"),
        secret("password", "hunter2"),
        Variable {
            enabled: false,
            ..Variable::plain("old", "x")
        },
    ];
    collection.auth = Auth::Bearer {
        token: "{{token}}".into(),
    };
    collection
}

fn environment() -> Environment {
    let mut environment = Environment::new("Staging");
    environment.variables = vec![
        Variable::plain("baseUrl", "https://staging.example.com"),
        secret("api-key", "k3y"),
        secret("password", "hunter2"),
    ];
    environment
}

/// The syntax errors of `source` as TypeScript.
fn syntax_errors(source: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    parsed
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message.to_string())
        .collect()
}

#[test]
fn the_file_is_valid_typescript_with_one_test_per_request() {
    let exported = to_playwright(&sample(), Some(&environment()), &[]);
    let spec = &exported.spec;
    assert_eq!(syntax_errors(spec), Vec::<String>::new(), "{spec}");
    assert!(
        spec.contains("import { test, expect, type APIRequestContext } from '@playwright/test';")
    );
    assert!(spec.contains("with the environment \"Staging\""));
    assert!(spec.contains("test.describe(\"Tea \\\"shop\\\"\", () => {"));
    assert!(spec.contains("  test.describe(\"Users\", () => {\n    const folder1: Scope = "));
    for name in ["Login", "Upload", "Form", "File", "Text"] {
        assert_eq!(
            spec.matches(&format!("test(\"{name}\", async ({{ request }})"))
                .count(),
            1
        );
    }
    assert!(
        spec.contains(
            "scopes: [collection, environment, folder1, { variables: { \"user\": \"ada\" }"
        )
    );
    assert!(spec.contains(
        "scopes: [collection, environment, { variables: {}, before: null, after: null }]"
    ));
}

#[test]
fn secrets_are_read_from_the_process_environment_and_never_written() {
    let exported = to_playwright(&sample(), Some(&environment()), &[]);
    assert!(!exported.spec.contains("hunter2"));
    assert!(!exported.spec.contains("k3y"));
    assert!(
        exported
            .spec
            .contains("\"password\": process.env.PASSWORD ?? ''")
    );
    assert!(
        exported
            .spec
            .contains("\"api-key\": process.env.API_KEY ?? ''")
    );
    assert!(
        exported
            .spec
            .contains("\"baseUrl\": \"https://staging.example.com\"")
    );
    assert!(!exported.spec.contains("\"old\""));
    let example = exported.env_example.unwrap();
    assert!(example.contains("Tea \"shop\""));
    assert!(example.ends_with("\nPASSWORD=\nAPI_KEY=\n"));
    let secrets: Vec<_> = exported
        .left_out
        .iter()
        .filter_map(|skipped| match &skipped.what {
            SkippedKind::SecretFromEnvironment { name, variable } => {
                Some((skipped.item.as_str(), name.as_str(), variable.as_str()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        secrets,
        [
            ("Tea \"shop\"", "password", "PASSWORD"),
            ("Staging", "api-key", "API_KEY"),
            ("Staging", "password", "PASSWORD"),
        ]
    );
}

#[test]
fn without_secrets_there_is_no_env_example() {
    let collection = empty("Plain", vec![Item::Request(Request::new("Ping"))]);
    let exported = to_playwright(&collection, None, &[]);
    assert_eq!(exported.env_example, None);
    assert_eq!(exported.left_out, []);
    assert!(
        exported
            .spec
            .contains("const environment: Scope = { variables: {}, before: null, after: null };")
    );
    assert!(!exported.spec.contains("with the environment"));
    assert_eq!(syntax_errors(&exported.spec), Vec::<String>::new());
}

#[test]
fn requests_carry_method_url_params_headers_bodies_and_settings() {
    let spec = to_playwright(&sample(), None, &[]).spec;
    assert!(spec.contains("method: \"POST\""));
    assert!(spec.contains("url: \"{{baseUrl}}/users/:id?verbose=1\""));
    assert!(spec.contains("pathParams: [[\"id\", \"{{userId}}\"]]"));
    assert!(spec.contains("headers: [[\"X-Client\", \"e2e\"]]"));
    assert!(!spec.contains("X-Old"));
    assert!(spec.contains(
        "body: { kind: 'text', text: \"{\\\"user\\\": \\\"{{user}}\\\"}\", contentType: \"application/json\" }"
    ));
    assert!(spec.contains(
        "body: { kind: 'text', text: \"hello\", contentType: \"text/plain; charset=utf-8\" }"
    ));
    assert!(spec.contains("body: { kind: 'form', fields: [[\"user\", \"ada\"]] }"));
    assert!(spec.contains(
        "body: { kind: 'multipart', fields: [[\"title\", \"Me\", false], [\"image\", \"img/me.png\", true]] }"
    ));
    assert!(spec.contains("body: { kind: 'file', path: \"data.bin\" }"));
    assert!(spec.contains(
        "body: { kind: 'graphql', query: \"{ tea }\", variables: \"{}\", operation: \"Tea\" }"
    ));
    // Login stops at redirects with 5 s; inside "Users" certificates are not checked.
    assert!(spec.contains(
        "followRedirects: false,\n      ignoreHTTPSErrors: true,\n      timeoutMs: 5000"
    ));
    assert!(
        spec.contains(
            "followRedirects: true,\n    ignoreHTTPSErrors: false,\n    timeoutMs: 30000"
        )
    );
}

#[test]
fn auth_is_inherited_and_unsupported_kinds_are_reported() {
    let exported = to_playwright(&sample(), None, &[]);
    let spec = &exported.spec;
    // Login, Form and Graph inherit the collection's bearer token.
    assert_eq!(
        spec.matches("auth: { kind: 'bearer', token: \"{{token}}\" }")
            .count(),
        3
    );
    assert!(spec.contains(
        "auth: { kind: 'apiKey', name: \"X-Key\", value: \"{{apiKey}}\", inQuery: true }"
    ));
    assert!(
        spec.contains("auth: { kind: 'basic', username: \"ada\", password: \"{{password}}\" }")
    );
    assert!(spec.contains("auth: { kind: 'none' }"));
    assert!(exported.left_out.contains(&Skipped {
        item: "Text".into(),
        what: SkippedKind::Auth("oauth2".into()),
    }));
}

#[test]
fn scripts_become_functions_of_the_script_api() {
    let exported = to_playwright(&sample(), None, &[]);
    let spec = &exported.spec;
    assert!(spec.contains(
        "before: async ({ req, res, env, cdog, log, console, test, expect }) => {\nreq.setHeader('X-Trace', '1');\n}"
    ));
    assert!(spec.contains("expect(res.status).toBe(200);"));
    assert!(
        spec.contains("const folder1: Scope = { variables: { \"shop\": \"main\" }, before: async")
    );
    // A script for Postman's API stays as a comment, its `*/` defused.
    assert!(spec.contains("before: null /* uses another tool's script API, left out:\n// pm.variables.set('a', 1); // * /\n*/"));
    assert!(exported.left_out.contains(&Skipped {
        item: "Upload".into(),
        what: SkippedKind::ForeignScript,
    }));
}

#[test]
fn other_tools_apis_are_recognised_by_name_only() {
    let mut request = Request::new("R");
    request.scripts.pre_request = "const npm = 1; npm.x; obj.pm.y; $bru.z;".into();
    request.scripts.post_response = "bru.setVar('a', 1);".into();
    let collection = empty("C", vec![Item::Request(request)]);
    let exported = to_playwright(&collection, None, &[]);
    assert!(exported.spec.contains("const npm = 1; npm.x;"));
    assert_eq!(
        exported.left_out,
        [Skipped {
            item: "R".into(),
            what: SkippedKind::ForeignScript,
        }]
    );
}

#[test]
fn secret_names_become_environment_variable_names() {
    assert_eq!(env_name("apiToken"), "API_TOKEN");
    assert_eq!(env_name("api-key"), "API_KEY");
    assert_eq!(env_name("client secret 2"), "CLIENT_SECRET_2");
    assert_eq!(env_name("OAuthToken"), "OAUTH_TOKEN");
    assert_eq!(env_name("2fa"), "SECRET_2FA");
    assert_eq!(env_name("--"), "SECRET");
}

fn flow(name: &str, source: &str) -> Flow {
    Flow {
        name: name.into(),
        source: source.into(),
    }
}

#[test]
fn flows_become_tests_that_find_requests_by_path() {
    let source = "interface A { id: string }\n\
        test.each(dataFile('users.csv'))('is $name', { retries: 1 }, async (user) => {\n  \
        const res = await step('signs in', () => send('Users/Login', { variables: user }));\n  \
        expect(res.json<A>().id).toBe('1');\n});";
    let exported = to_playwright(&sample(), None, &[flow("sign \"in\"", source)]);
    let spec = &exported.spec;
    assert_eq!(syntax_errors(spec), Vec::<String>::new(), "{spec}");
    assert!(spec.contains("const requests: Record<string, Call> = {};"));
    assert!(spec.contains("    requests[\"Users/Login\"] ??= request1;\n    test(\"Login\""));
    assert!(spec.contains("  requests[\"Text\"] ??= request5;"));
    assert!(spec.contains("test.describe('Flows', () => {"));
    assert!(spec.contains("  test.describe(\"sign \\\"in\\\"\", () => {\n    (({ test, step"));
    assert!(spec.contains(source));

    // Without flows the file has nothing of them.
    let plain = to_playwright(&sample(), None, &[]).spec;
    assert!(!plain.contains("flowApi") && !plain.contains("requests["));
}

#[test]
fn flows_that_would_break_the_file_stay_as_a_comment() {
    let flows = [
        flow("open", "test('a', () => {"),
        flow("waits", "await Promise.resolve();\ntest('a', () => {});"),
        flow("fine", "test('a', async () => { await send('Form'); });"),
    ];
    let exported = to_playwright(&sample(), None, &flows);
    assert_eq!(syntax_errors(&exported.spec), Vec::<String>::new());
    assert!(exported.spec.contains("\n// await Promise.resolve();\n"));
    let left_out: Vec<_> = exported
        .left_out
        .iter()
        .filter(|skipped| skipped.what == SkippedKind::Flow)
        .map(|skipped| skipped.item.as_str())
        .collect();
    assert_eq!(left_out, ["open", "waits"]);
}

#[test]
fn reading_xml_is_added_where_it_is_used() {
    let spec = |script: &str| {
        let mut request = login();
        request.scripts.post_response = script.into();
        to_playwright(&empty("Shop", vec![Item::Request(request)]), None, &[]).spec
    };
    let defined = "Object.defineProperty(globalThis, '__parseXml'";
    assert!(!spec("res.json();").contains(defined));
    let with_xml = spec("test('a', () => expect(res.xml().name).toBe('a'));");
    assert!(with_xml.contains(defined));
    let allocator = Allocator::default();
    let source_type = SourceType::ts();
    let parsed = Parser::new(&allocator, &with_xml, source_type).parse();
    assert!(parsed.diagnostics.is_empty());
}
