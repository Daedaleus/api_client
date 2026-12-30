use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use cdog_interchange::data_file::DataRow;

use super::*;
use crate::test_support::Fixture;
use crate::testing::{FakeHttpSender, response};

#[expect(
    clippy::unnecessary_wraps,
    reason = "the fake sender replies with results"
)]
fn ok() -> Result<cdog_domain::exchange::Response, crate::ports::TransportError> {
    Ok(response(200, "text/plain", ""))
}

fn row(user: &str) -> DataRow {
    DataRow {
        values: vec![("user".into(), user.into())],
    }
}

/// Health asks for `{{user}}`, which its own variable sets to "own".
fn with_user_url(fixture: &Fixture) {
    let mut health = fixture.draft(&fixture.health);
    health.url = "https://health.example.com/{{user}}".into();
    health.variables = vec![VariableDraft {
        name: "user".into(),
        value: "own".into(),
        enabled: false,
        secret: false,
    }];
    fixture.save(health).unwrap();
}

fn health_only() -> RunPlan {
    RunPlan {
        only: Some("Health".into()),
        ..RunPlan::default()
    }
}

fn urls(fixture: &Fixture) -> Vec<String> {
    fixture
        .http
        .sent()
        .iter()
        .map(|request| request.url.to_string())
        .collect()
}

#[test]
fn iterations_follow_the_data_unless_given() {
    let mut plan = RunPlan::default();
    assert_eq!(plan.iteration_count(), 1);
    plan.data = vec![row("a"), row("b")];
    assert_eq!(plan.iteration_count(), 2);
    plan.iterations = Some(0);
    assert_eq!(plan.iteration_count(), 1);
    plan.iterations = Some(5);
    assert_eq!(plan.iteration_count(), 5);
}

#[tokio::test]
async fn each_iteration_takes_its_data_row_over_the_request_variable() {
    let fixture = Fixture::with_http(FakeHttpSender::new().reply(ok()).reply(ok()).reply(ok()));
    with_user_url(&fixture);
    let plan = RunPlan {
        data: vec![row("alice"), row("bob")],
        iterations: Some(3),
        ..health_only()
    };
    let report = fixture.app.run(&fixture.collection, &plan).await.unwrap();
    let iterations: Vec<_> = report
        .results
        .iter()
        .map(|result| result.iteration)
        .collect();
    assert_eq!(iterations, [1, 2, 3]);
    assert_eq!(report.stopped, None);
    // More iterations than rows: the last row again.
    assert_eq!(
        urls(&fixture),
        [
            "https://health.example.com/alice",
            "https://health.example.com/bob",
            "https://health.example.com/bob"
        ]
    );
}

#[tokio::test]
async fn data_variables_are_added_when_the_request_has_none() {
    let fixture = Fixture::with_http(FakeHttpSender::new().reply(ok()));
    let mut health = fixture.draft(&fixture.health);
    health.url = "https://health.example.com/{{user}}".into();
    fixture.save(health).unwrap();
    let plan = RunPlan {
        data: vec![row("carol")],
        ..health_only()
    };
    let report = fixture.app.run(&fixture.collection, &plan).await.unwrap();
    assert_eq!(report.failed(true), 0);
    assert_eq!(urls(&fixture), ["https://health.example.com/carol"]);
}

#[tokio::test]
async fn stops_on_the_first_failure_when_asked() {
    let fixture = Fixture::with_http(
        FakeHttpSender::new()
            .reply(Ok(response(500, "text/plain", "")))
            .reply(ok())
            .reply(Ok(response(500, "text/plain", "")))
            .reply(ok()),
    );
    let mut health = fixture.draft(&fixture.health);
    health.url = "https://health.example.com".into();
    fixture.save(health).unwrap();
    let mut plan = RunPlan {
        environment: Some("Dev".into()),
        stop_on_failure: true,
        ..RunPlan::default()
    };
    let report = fixture.app.run(&fixture.collection, &plan).await.unwrap();
    assert_eq!(report.results.len(), 1);
    assert_eq!(report.stopped, Some(RunStop::Failure));

    // An error status that does not count as failed goes on.
    plan.allow_error_status = true;
    let report = fixture.app.run(&fixture.collection, &plan).await.unwrap();
    assert_eq!(report.results.len(), 2);
    assert_eq!(report.stopped, None);
}

#[tokio::test]
async fn reports_each_result_and_stops_when_cancelled() {
    let fixture = Fixture::with_http(FakeHttpSender::new().reply(ok()).reply(ok()));
    with_user_url(&fixture);
    let cancel = AtomicBool::new(false);
    let mut seen = Vec::new();
    let plan = RunPlan {
        environment: Some("Dev".into()),
        // Cancelling cuts a long pause short.
        delay: Duration::from_secs(30),
        ..RunPlan::default()
    };
    let started = Instant::now();
    let report = fixture
        .app
        .run_watched(
            &fixture.collection,
            &plan,
            |result| {
                seen.push(result.path.join("/"));
                cancel.store(true, Ordering::Relaxed);
            },
            &cancel,
        )
        .await
        .unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(seen, ["Auth/Login"]);
    assert_eq!(report.results.len(), 1);
    assert_eq!(report.stopped, Some(RunStop::Cancelled));

    // Cancelled before it starts: nothing is sent.
    let report = fixture
        .app
        .run_watched(&fixture.collection, &plan, |_| {}, &cancel)
        .await
        .unwrap();
    assert_eq!(report.results.len(), 0);
    assert_eq!(report.stopped, Some(RunStop::Cancelled));
    assert_eq!(fixture.http.sent().len(), 1);
}

#[tokio::test]
async fn waits_between_requests() {
    let fixture = Fixture::with_http(FakeHttpSender::new().reply(ok()).reply(ok()));
    with_user_url(&fixture);
    let plan = RunPlan {
        environment: Some("Dev".into()),
        delay: Duration::from_millis(120),
        ..RunPlan::default()
    };
    let started = Instant::now();
    let report = fixture.app.run(&fixture.collection, &plan).await.unwrap();
    assert_eq!(report.results.len(), 2);
    // One pause: between the two requests, not before the first.
    assert!(started.elapsed() >= Duration::from_millis(120));
}

#[tokio::test]
async fn reads_data_files_by_their_extension() {
    let fixture = Fixture::with_http(FakeHttpSender::new());
    fixture.store.add_file("users.csv", "user\nalice\n");
    let rows = fixture.app.read_data_file(Path::new("users.csv")).unwrap();
    assert_eq!(rows, [row("alice")]);

    fixture.store.add_file("users.json", "{}");
    let error = fixture
        .app
        .read_data_file(Path::new("users.json"))
        .unwrap_err();
    assert_eq!(error.user_text().key, crate::text::keys::DATA_FILE_INVALID);

    let error = fixture
        .app
        .read_data_file(Path::new("users.txt"))
        .unwrap_err();
    assert_eq!(error.user_text().key, crate::text::keys::DATA_FILE_FORMAT);
    assert!(
        fixture
            .app
            .read_data_file(Path::new("missing.csv"))
            .is_err()
    );
}
