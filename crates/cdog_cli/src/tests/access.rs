use std::path::Path;

use cdog_domain::access::{ExpectedAccess, ExpectedStatus};
use cdog_domain::collection::Request;
use cdog_domain::environment::{Environment, Variable};
use wiremock::matchers::{path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;

/// `Orders` asked as `Dev` (200 expected) and `Dev/Guest` (403 expected).
fn collection(dir: &Path, server: &str) -> std::path::PathBuf {
    let root = dir.join("api");
    cdog_storage::create::create_collection(&root, "Shop").unwrap();
    let mut orders = Request::new("Orders");
    orders.url = "{{baseUrl}}/orders?as={{role}}".into();
    cdog_storage::create::create_request(&root, &orders).unwrap();
    let mut dev = Environment::new("Dev");
    dev.variables.push(Variable::plain("baseUrl", server));
    dev.variables.push(Variable::plain("role", "customer"));
    let mut guest = Environment::new("Guest");
    guest.parent = Some(dev.id);
    guest.variables.push(Variable::plain("role", "guest"));
    let mut access = ExpectedAccess::default();
    for (environment, status) in [(&dev, 200), (&guest, 403)] {
        cdog_storage::environment_file::create_environment(&root, environment).unwrap();
        let expected = ExpectedStatus {
            environment: environment.id,
            name: environment.name.clone(),
            status,
        };
        access.expect(orders.id, "Orders", expected);
    }
    cdog_storage::write_expected_access(&root, &access).unwrap();
    root
}

fn check(args: &AccessArgs) -> (Outcome, String, String) {
    let keys = KeyConfig {
        identity_file: args.collection.join("identity.txt"),
        ci_identity: None,
        ssh_dir: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let outcome = check_access(args, &Texts::new("en"), keys, &mut out, &mut err);
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (outcome, text(out), text(err))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_role_that_may_too_much_fails_the_check() {
    let server = MockServer::start().await;
    for role in ["customer", "guest"] {
        Mock::given(path("/orders"))
            .and(query_param("as", role))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;
    }
    let temp = tempfile::tempdir().unwrap();
    let args = AccessArgs {
        collection: collection(temp.path(), &server.uri()),
        env: Vec::new(),
        only: None,
        format: Format::Text,
        delay: 0,
    };
    let results = tokio::task::spawn_blocking(move || {
        let with = |change: fn(&mut AccessArgs)| {
            let mut args = args.clone();
            change(&mut args);
            check(&args)
        };
        [
            with(|_| {}),
            with(|args| args.format = Format::Json),
            with(|args| args.format = Format::Junit),
            with(|args| args.env = vec!["Dev".into()]),
            with(|args| args.only = Some("Nothing".into())),
            with(|args| args.collection.push("missing")),
        ]
    })
    .await
    .unwrap();
    let [all, json, junit, dev, nothing, missing] = results;
    assert_eq!(all.0, Outcome::Failed, "{}", all.2);
    assert_eq!(
        all.1,
        "Shop\nDev\n  ✓ 200 GET Orders\nDev/Guest\n  ✗ 200 GET Orders  – expected 403\n\
         2 requests: 1 passed, 1 failed\n"
    );
    let json: serde_json::Value = serde_json::from_str(&json.1).unwrap();
    assert_eq!(json["results"][1]["environment"], "Dev/Guest");
    assert_eq!(json["results"][1]["expected"], 403);
    assert_eq!(json["results"][1]["passed"], false);
    assert!(junit.1.contains("tests=\"2\" failures=\"1\""));
    let failure = "classname=\"Dev/Guest\" name=\"GET Orders\"><failure message=\"expected 403\"/>";
    assert!(junit.1.contains(failure), "{}", junit.1);
    assert_eq!(dev.0, Outcome::Passed);
    assert_eq!(nothing.0, Outcome::Error);
    assert!(nothing.2.contains("Nothing"), "{}", nothing.2);
    assert_eq!(missing.0, Outcome::Error);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_does_not_answer_is_no_403() {
    let temp = tempfile::tempdir().unwrap();
    let args = AccessArgs {
        collection: collection(temp.path(), "http://127.0.0.1:1"),
        env: vec!["Dev/Guest".into()],
        only: None,
        format: Format::Text,
        delay: 0,
    };
    let (outcome, out, _) = tokio::task::spawn_blocking(move || check(&args))
        .await
        .unwrap();
    assert_eq!(outcome, Outcome::Failed);
    assert!(out.contains("✗ --- GET Orders  – "), "{out}");
}
