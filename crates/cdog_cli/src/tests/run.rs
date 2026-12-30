use std::path::Path;

use cdog_domain::collection::Request;
use cdog_domain::environment::{Environment, Variable};
use cdog_domain::product::{APP_ID, LEGACY_APP_ID};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;

/// A collection on disk with `Health` and `Fails`, and the environment
/// `Local` pointing at `server`.
fn collection(dir: &Path, server: &str) -> PathBuf {
    let root = dir.join("api");
    cdog_storage::create::create_collection(&root, "Shop").unwrap();
    let mut health = Request::new("Health");
    health.url = "{{baseUrl}}/health".into();
    cdog_storage::create::create_request(&root, &health).unwrap();
    let mut fails = Request::new("Fails");
    fails.url = "{{baseUrl}}/fails".into();
    cdog_storage::create::create_request(&root, &fails).unwrap();
    let mut local = Environment::new("Local");
    local.variables.push(Variable::plain("baseUrl", server));
    cdog_storage::environment_file::create_environment(&root, &local).unwrap();
    root
}

fn keys(dir: &Path) -> KeyConfig {
    KeyConfig {
        identity_file: dir.join("identity.txt"),
        ci_identity: None,
        ssh_dir: None,
    }
}

fn args(collection: &Path) -> RunArgs {
    RunArgs {
        collection: collection.to_owned(),
        env: Some("Local".into()),
        only: None,
        format: Format::Text,
        allow_error_status: false,
        check_schema: false,
        data: None,
        iterations: None,
        delay: 0,
        bail: false,
    }
}

/// Runs and returns the outcome, stdout and stderr.
fn run_with(args: &RunArgs, dir: &Path) -> (Outcome, String, String) {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let outcome = run(args, &Texts::new("en"), keys(dir), &mut out, &mut err);
    (
        outcome,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

async fn server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/health"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/fails"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;
    server
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_reports_every_request_and_fails_on_error_status() {
    let server = server().await;
    let temp = tempfile::tempdir().unwrap();
    let root = collection(temp.path(), &server.uri());
    let args = args(&root);
    let (outcome, out, err) = tokio::task::spawn_blocking({
        let dir = temp.path().to_owned();
        move || run_with(&args, &dir)
    })
    .await
    .unwrap();
    assert_eq!(outcome, Outcome::Failed, "{out}{err}");
    assert!(out.starts_with("Shop · environment Local\n"), "{out}");
    assert!(out.contains("✓ 200 GET  Health"), "{out}");
    assert!(out.contains("✗ 503 GET  Fails"), "{out}");
    assert!(out.ends_with("2 requests: 1 passed, 1 failed\n"), "{out}");
    assert_eq!(err, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn options_choose_requests_formats_and_what_fails() {
    let server = server().await;
    let temp = tempfile::tempdir().unwrap();
    let root = collection(temp.path(), &server.uri());
    let dir = temp.path().to_owned();
    let results = tokio::task::spawn_blocking(move || {
        let mut only = args(&root);
        only.only = Some("Health".into());
        only.format = Format::Junit;
        let lenient = RunArgs {
            allow_error_status: true,
            format: Format::Json,
            ..args(&root)
        };
        (run_with(&only, &dir), run_with(&lenient, &dir))
    })
    .await
    .unwrap();
    let ((only_outcome, junit, _), (lenient_outcome, json, _)) = results;
    assert_eq!(only_outcome, Outcome::Passed);
    assert!(junit.contains("tests=\"1\" failures=\"0\""), "{junit}");
    assert_eq!(lenient_outcome, Outcome::Passed);
    assert!(json.contains("\"passed\": true"), "{json}");
}

#[test]
fn runs_that_cannot_start_are_errors() {
    let temp = tempfile::tempdir().unwrap();
    let (outcome, out, err) = run_with(&args(&temp.path().join("missing")), temp.path());
    assert_eq!(outcome, Outcome::Error);
    assert_eq!(out, "");
    assert!(err.starts_with("Error: "), "{err}");

    let root = collection(temp.path(), "http://127.0.0.1:9");
    let mut unknown = args(&root);
    unknown.env = Some("Prod".into());
    let (outcome, _, err) = run_with(&unknown, temp.path());
    assert_eq!(outcome, Outcome::Error);
    assert_eq!(err, "Error: No environment named “Prod”.\n");

    let mut no_data = args(&root);
    no_data.data = Some(temp.path().join("rows.txt"));
    let (outcome, _, err) = run_with(&no_data, temp.path());
    assert_eq!(outcome, Outcome::Error);
    assert!(err.contains("rows.txt"), "{err}");
}

#[tokio::test(flavor = "multi_thread")]
async fn data_files_iterations_and_bail() {
    let server = server().await;
    let temp = tempfile::tempdir().unwrap();
    let root = collection(temp.path(), "http://127.0.0.1:9");
    // The data file points at the server, over the environment.
    let data = temp.path().join("rows.csv");
    std::fs::write(&data, format!("baseUrl\n{0}\n{0}\n", server.uri())).unwrap();
    let dir = temp.path().to_owned();
    let (data_run, bail_run) = tokio::task::spawn_blocking(move || {
        let data_run = RunArgs {
            only: Some("Health".into()),
            data: Some(data),
            delay: 1,
            ..args(&root)
        };
        let bail_run = RunArgs {
            data: data_run.data.clone(),
            iterations: Some(3),
            bail: true,
            ..args(&root)
        };
        (run_with(&data_run, &dir), run_with(&bail_run, &dir))
    })
    .await
    .unwrap();
    let (outcome, out, err) = data_run;
    assert_eq!(outcome, Outcome::Passed, "{out}{err}");
    assert!(out.contains("Iteration 2\n"), "{out}");
    assert!(out.ends_with("2 requests: 2 passed, 0 failed\n"), "{out}");
    // Fails comes first in the tree and fails: nothing runs after it.
    let (outcome, out, _) = bail_run;
    assert_eq!(outcome, Outcome::Failed);
    assert!(out.contains("Stopped after the first failure."), "{out}");
    assert!(out.contains("1 requests: 0 passed, 1 failed"), "{out}");
}

#[test]
fn the_program_parses_its_command_line() {
    assert_eq!(
        main(["clidog", "--version"].map(Into::into)),
        ExitCode::SUCCESS
    );
    assert_eq!(main(["clidog", "run"].map(Into::into)), ExitCode::from(2));
    let temp = tempfile::tempdir().unwrap();
    let missing = temp.path().join("missing").display().to_string();
    assert_eq!(
        main(["clidog".to_owned(), "run".into(), missing].map(Into::into)),
        ExitCode::from(2)
    );
    assert_eq!(ExitCode::from(Outcome::Passed), ExitCode::SUCCESS);
    assert_eq!(ExitCode::from(Outcome::Failed), ExitCode::from(1));
    // Under its former name as long as the desktop app has not renamed it.
    let folder = config_dir();
    assert!(folder.ends_with(APP_ID) || folder.ends_with(LEGACY_APP_ID));
}

#[tokio::test(flavor = "multi_thread")]
async fn responses_can_be_checked_against_the_description() {
    let server = server().await;
    let temp = tempfile::tempdir().unwrap();
    let root = collection(temp.path(), &server.uri());
    let opened = cdog_storage::load_collection(&root).unwrap();
    let requests: Vec<String> = opened
        .collection
        .items
        .iter()
        .filter_map(|item| match item {
            cdog_domain::collection::Item::Request(request) => Some(request.id),
            cdog_domain::collection::Item::Folder(_) => None,
        })
        .map(|id| format!(r#""{id}": {{"responses": {{"200": {{}}}}}}"#))
        .collect();
    let schema = format!(
        r#"{{"format": "cdog/schema", "version": 1, "definitions": {{}}, "requests": {{{}}}}}"#,
        requests.join(",")
    );
    std::fs::write(root.join(".schema.json"), schema).unwrap();
    let checked = RunArgs {
        check_schema: true,
        allow_error_status: true,
        ..args(&root)
    };
    let (outcome, out, _) = tokio::task::spawn_blocking({
        let dir = temp.path().to_owned();
        move || run_with(&checked, &dir)
    })
    .await
    .unwrap();
    assert_eq!(outcome, Outcome::Failed);
    assert!(out.contains("✓ OpenAPI schema"), "{out}");
    assert!(out.contains("status 503 is not documented"), "{out}");
}
