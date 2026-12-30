use std::time::Duration;

use tokio::sync::broadcast;
use tokio::time::timeout;

use super::*;
use crate::Command;
use crate::test_support::Fixture;
use crate::testing::{FakeHttpSender, response};
use crate::text::keys;
use crate::view::{RunOutcomeView, RunResult, RunStop};

fn ok() -> FakeHttpSender {
    FakeHttpSender::new()
        .reply(Ok(response(200, "text/plain", "one")))
        .reply(Ok(response(201, "text/plain", "two")))
}

fn with_health_url(fixture: &Fixture) {
    let mut health = fixture.draft(&fixture.health);
    health.url = "https://health.example.com".into();
    fixture.save(health).unwrap();
}

fn start(fixture: &Fixture, settings: CollectionRunSettings) -> Result<CommandAck, AppError> {
    fixture.app.execute(Command::StartCollectionRun {
        collection_id: fixture.collection.clone(),
        settings,
    })
}

/// One result of a run as the UI gets it.
struct Progress {
    run_id: RunId,
    request_id: String,
    result: RunResult,
    outcome: RunOutcomeView,
}

/// The progress of a run until its end, and why it stopped.
async fn follow(events: &mut broadcast::Receiver<AppEvent>) -> (Vec<Progress>, Option<RunStop>) {
    let mut results = Vec::new();
    loop {
        let event = timeout(Duration::from_secs(5), events.recv())
            .await
            .expect("event within 5 s")
            .expect("channel open");
        match event {
            AppEvent::CollectionRunProgress {
                run_id,
                request_id,
                result,
                outcome,
                ..
            } => results.push(Progress {
                run_id,
                request_id,
                result,
                outcome,
            }),
            AppEvent::CollectionRunFinished { stopped, .. } => return (results, stopped),
            _ => {}
        }
    }
}

#[tokio::test]
async fn a_run_reports_each_result_and_keeps_the_responses() {
    let fixture = Fixture::with_http(ok());
    with_health_url(&fixture);
    let mut events = fixture.app.subscribe();
    let ack = start(
        &fixture,
        CollectionRunSettings {
            environment_id: Some(fixture.dev.clone()),
            // The collection itself is the whole of it.
            item_id: Some(fixture.collection.clone()),
            ..CollectionRunSettings::default()
        },
    )
    .unwrap();
    assert!(matches!(
        ack,
        CommandAck::CollectionRunStarted { total: 2, .. }
    ));
    let (results, stopped) = follow(&mut events).await;
    assert_eq!(stopped, None);
    let paths: Vec<_> = results
        .iter()
        .map(|progress| progress.result.path.join("/"))
        .collect();
    assert_eq!(paths, ["Auth/Login", "Health"]);
    assert_eq!(results[0].request_id, fixture.login);
    assert!(matches!(&results[1].outcome, RunOutcomeView::Completed(view) if view.status == 201));
    // The response of a run's request can be saved like a single send's.
    fixture
        .app
        .execute(Command::SaveResponseBody {
            run_id: results[0].run_id,
            file: "login.txt".into(),
        })
        .unwrap();
    assert_eq!(fixture.store.written("login.txt").unwrap(), b"one");
}

#[tokio::test]
async fn a_folder_runs_alone_and_a_run_can_be_cancelled() {
    let fixture = Fixture::with_http(ok());
    with_health_url(&fixture);
    let mut events = fixture.app.subscribe();
    let ack = start(
        &fixture,
        CollectionRunSettings {
            environment_id: Some(fixture.dev.clone()),
            item_id: Some(fixture.auth.clone()),
            iterations: Some(5),
            delay_ms: 30_000,
            ..CollectionRunSettings::default()
        },
    )
    .unwrap();
    let CommandAck::CollectionRunStarted {
        collection_run_id,
        total,
    } = ack
    else {
        panic!("unexpected {ack:?}");
    };
    assert_eq!(total, 5);
    // The first request goes out at once, then the run pauses.
    let first = timeout(Duration::from_secs(5), async {
        loop {
            if let Ok(AppEvent::CollectionRunProgress { result, .. }) = events.recv().await {
                return result;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(first.path, ["Auth", "Login"]);
    let ack = fixture
        .app
        .execute(Command::CancelCollectionRun { collection_run_id })
        .unwrap();
    assert_eq!(ack, CommandAck::CollectionRunCancelled);
    let (rest, stopped) = follow(&mut events).await;
    assert!(rest.is_empty());
    assert_eq!(stopped, Some(RunStop::Cancelled));
    // Cancelling a run that is over is fine.
    assert_eq!(
        fixture
            .app
            .execute(Command::CancelCollectionRun { collection_run_id })
            .unwrap(),
        CommandAck::CollectionRunCancelled
    );
}

#[tokio::test]
async fn runs_that_cannot_start_say_why_at_once() {
    let fixture = Fixture::with_http(FakeHttpSender::new());
    let unknown_environment = start(
        &fixture,
        CollectionRunSettings {
            environment_id: Some("nope".into()),
            ..CollectionRunSettings::default()
        },
    );
    assert_eq!(unknown_environment.unwrap_err(), AppError::UnknownItem);
    let unknown_item = start(
        &fixture,
        CollectionRunSettings {
            item_id: Some(cdog_domain::collection::ItemId::new().to_string()),
            ..CollectionRunSettings::default()
        },
    );
    assert_eq!(unknown_item.unwrap_err(), AppError::UnknownItem);
    let not_an_id = start(
        &fixture,
        CollectionRunSettings {
            item_id: Some("x".into()),
            ..CollectionRunSettings::default()
        },
    );
    assert!(not_an_id.is_err());
    fixture.store.add_file("rows.json", "{}");
    let bad_data = start(
        &fixture,
        CollectionRunSettings {
            data_file: Some("rows.json".into()),
            ..CollectionRunSettings::default()
        },
    );
    assert_eq!(
        bad_data.unwrap_err().user_text().key,
        keys::DATA_FILE_INVALID
    );
}

#[tokio::test]
async fn data_rows_set_the_iterations() {
    let fixture = Fixture::with_http(ok());
    let mut health = fixture.draft(&fixture.health);
    health.url = "https://health.example.com/{{user}}".into();
    fixture.save(health).unwrap();
    fixture.store.add_file("rows.csv", "user\nalice\nbob\n");
    let mut events = fixture.app.subscribe();
    let ack = start(
        &fixture,
        CollectionRunSettings {
            item_id: Some(fixture.health.clone()),
            data_file: Some("rows.csv".into()),
            ..CollectionRunSettings::default()
        },
    )
    .unwrap();
    assert!(matches!(
        ack,
        CommandAck::CollectionRunStarted { total: 2, .. }
    ));
    let (results, _) = follow(&mut events).await;
    let iterations: Vec<_> = results
        .iter()
        .map(|progress| progress.result.iteration)
        .collect();
    assert_eq!(iterations, [1, 2]);
    let urls: Vec<_> = fixture
        .http
        .sent()
        .iter()
        .map(|request| request.url.to_string())
        .collect();
    assert_eq!(
        urls,
        [
            "https://health.example.com/alice",
            "https://health.example.com/bob"
        ]
    );
}

#[tokio::test]
async fn one_iteration_can_be_repeated_with_its_data() {
    let fixture =
        Fixture::with_http(FakeHttpSender::new().reply(Ok(response(200, "text/plain", "again"))));
    let mut health = fixture.draft(&fixture.health);
    health.url = "https://health.example.com/{{user}}".into();
    fixture.save(health).unwrap();
    fixture.store.add_file("rows.csv", "user\nalice\nbob\n");
    let mut events = fixture.app.subscribe();
    let settings = |iteration| CollectionRunSettings {
        item_id: Some(fixture.health.clone()),
        data_file: Some("rows.csv".into()),
        only_iteration: Some(iteration),
        ..CollectionRunSettings::default()
    };
    let ack = start(&fixture, settings(2)).unwrap();
    assert!(matches!(
        ack,
        CommandAck::CollectionRunStarted { total: 1, .. }
    ));
    let (results, _) = follow(&mut events).await;
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].result.iteration, 2);
    assert_eq!(
        fixture.http.sent()[0].url.to_string(),
        "https://health.example.com/bob"
    );
    // An iteration the run does not have (the file got shorter) sends nothing.
    start(&fixture, settings(3)).unwrap();
    assert!(follow(&mut events).await.0.is_empty());
}
