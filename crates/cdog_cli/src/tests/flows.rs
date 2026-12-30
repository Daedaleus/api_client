use std::path::Path;

use cdog_domain::collection::Request;
use cdog_domain::environment::{Environment, Variable};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;

const ORDER: &str = r"
test('creates an order', async () => {
  const token = await send('Login');
  env.set('token', token.json<{ token: string }>().token);
  const order = await send('Order', { headers: { 'X-Flow': 'yes' } });
  expect(order.status).toBe(201);
});
test('is <wrong>', async () => {
  await step('orders', async () => {
    log('checking');
    const order = await send('Order');
    expect(order.status).toBe(201);
  });
});
";

/// A collection on disk with `Login` and `Order`, its flows and the
/// environment `Local` pointing at `server`.
fn collection(dir: &Path, server: &str, flows: &[(&str, &str)]) {
    cdog_storage::create::create_collection(dir, "Shop").unwrap();
    for (name, url) in [
        ("Login", "{{baseUrl}}/login"),
        ("Order", "{{baseUrl}}/order/{{token}}"),
    ] {
        let mut request = Request::new(name);
        request.url = url.into();
        cdog_storage::create::create_request(dir, &request).unwrap();
    }
    let mut local = Environment::new("Local");
    local.variables.push(Variable::plain("baseUrl", server));
    cdog_storage::environment_file::create_environment(dir, &local).unwrap();
    std::fs::create_dir(dir.join("flows")).unwrap();
    for (name, source) in flows {
        std::fs::write(dir.join(format!("flows/{name}.flow.ts")), source).unwrap();
    }
}

async fn server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/login"))
        .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"token":"t0k"}"#))
        .mount(&server)
        .await;
    // Only with the header a flow adds.
    Mock::given(path("/order/t0k"))
        .and(header("X-Flow", "yes"))
        .respond_with(ResponseTemplate::new(201))
        .mount(&server)
        .await;
    server
}

/// Runs the flows and returns the outcome, stdout and stderr.
async fn run(dir: &Path, only: Option<&str>, format: Format) -> (Outcome, String, String) {
    run_retrying(dir, only, format, 0).await
}

async fn run_retrying(
    dir: &Path,
    only: Option<&str>,
    format: Format,
    retries: u32,
) -> (Outcome, String, String) {
    let args = FlowsArgs {
        collection: dir.to_owned(),
        env: Some("Local".into()),
        only: only.map(Into::into),
        retries,
        format,
    };
    let keys = KeyConfig {
        identity_file: dir.join("identity.txt"),
        ci_identity: None,
        ssh_dir: None,
    };
    tokio::task::spawn_blocking(move || {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let outcome = run_flows(&args, &Texts::new("en"), keys, &mut out, &mut err);
        (
            outcome,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn flows_run_with_real_files_scripts_and_http() {
    let server = server().await;
    let temp = tempfile::tempdir().unwrap();
    let broken = "test('ok', () => {});\nthrow new Error('no');";
    collection(
        temp.path(),
        &server.uri(),
        &[("order", ORDER), ("broken", broken)],
    );

    let (outcome, out, err) = run(temp.path(), None, Format::Text).await;
    assert_eq!(outcome, Outcome::Failed, "{out}{err}");
    assert!(
        out.starts_with("Shop · environment Local\nbroken\n"),
        "{out}"
    );
    assert!(out.contains("✗ Flow broke off: "), "{out}");
    assert!(out.contains("✓ creates an order  ("), "{out}");
    assert!(out.contains("expected 404 to be 201 (line 12)"), "{out}");
    assert!(out.contains("\n      ✗ orders  ("), "{out}");
    assert!(
        out.contains("        > checking\n        404 GET  Order  ("),
        "{out}"
    );
    assert!(out.contains("        ✗ expected 404 to be 201\n"), "{out}");
    assert!(out.ends_with("2 tests: 1 passed, 1 failed\n"), "{out}");

    let (_, out, _) = run(temp.path(), None, Format::Json).await;
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["flows"][1]["name"], "order");
    assert_eq!(json["flows"][1]["passed"], false);
    assert_eq!(json["flows"][1]["tests"][0]["passed"], true);
    let first = &json["flows"][1]["tests"][0]["timeline"][0]["event"];
    assert_eq!(
        (&first["kind"], &first["request"]["path"]),
        (&"request".into(), &"Login".into())
    );

    let (_, out, _) = run(temp.path(), None, Format::Junit).await;
    assert!(
        out.contains("<testsuite name=\"broken\" tests=\"1\" failures=\"1\" time=\"0.000\">"),
        "{out}"
    );
    assert!(out.contains("name=\"is &lt;wrong&gt;\""), "{out}");
}

#[tokio::test(flavor = "multi_thread")]
async fn rows_come_from_files_and_failing_tests_run_again() {
    let temp = tempfile::tempdir().unwrap();
    let source = r"
let attempts = 0;
test.each(dataFile('users.csv'))('greets $name', (user) => {
  attempts += 1;
  expect(attempts).toBeGreaterThan(1);
  expect(user.age).toMatch(/^\d+$/);
});";
    collection(
        temp.path(),
        "http://127.0.0.1:9",
        &[
            ("users", source),
            ("hopeless", "test('a', () => { throw 1; });"),
        ],
    );
    std::fs::write(
        temp.path().join("flows/users.csv"),
        "name,age\nAda,36\nBob,41\n",
    )
    .unwrap();
    let (outcome, out, _) = run(temp.path(), None, Format::Text).await;
    assert_eq!(outcome, Outcome::Failed, "{out}");
    let (_, out, _) = run_retrying(temp.path(), Some("hopeless"), Format::Text, 1).await;
    assert!(out.contains("\n      Attempt 2\n"), "{out}");
    std::fs::remove_file(temp.path().join("flows/hopeless.flow.ts")).unwrap();
    let (outcome, out, _) = run_retrying(temp.path(), None, Format::Text, 1).await;
    assert_eq!(outcome, Outcome::Passed, "{out}");
    assert!(out.contains("✓ greets Ada  ("), "{out}");
    assert!(out.contains("ms)  – retried 1×\n"), "{out}");
    assert!(out.contains("✓ greets Bob  ("), "{out}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_flow_that_cannot_be_sent_shows_why() {
    let temp = tempfile::tempdir().unwrap();
    let source = "test('order', async () => { await send('Order'); });";
    collection(temp.path(), "http://127.0.0.1:9", &[("order", source)]);
    let (outcome, out, _) = run(temp.path(), None, Format::Text).await;
    assert_eq!(outcome, Outcome::Failed);
    assert!(out.contains("variable_unknown (token)"), "{out}");
    assert!(out.contains("      --- GET  Order  – "), "{out}");
}

#[tokio::test(flavor = "multi_thread")]
async fn passing_flows_pass_and_missing_ones_are_an_error() {
    let temp = tempfile::tempdir().unwrap();
    collection(
        temp.path(),
        "http://127.0.0.1:9",
        &[("fine", "test('a', () => {});")],
    );
    let (outcome, out, _) = run(temp.path(), Some("fine"), Format::Text).await;
    assert_eq!(outcome, Outcome::Passed, "{out}");
    let (outcome, _, err) = run(temp.path(), Some("other"), Format::Text).await;
    assert_eq!(outcome, Outcome::Error);
    assert_eq!(err, "Error: No flow named “other”.\n");
    let (outcome, _, err) = run(&temp.path().join("nowhere"), None, Format::Text).await;
    assert_eq!(outcome, Outcome::Error);
    assert!(err.starts_with("Error: "), "{err}");
}
