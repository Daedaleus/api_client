use tokio::time::timeout;

use super::*;
use crate::command::{Command, Query};
use crate::test_support::Fixture;
use crate::testing::{FakeHttpSender, response};
use crate::view::{RunResultOutcome, TryPlace};

/// The health request with a query parameter, and what tries its values.
fn fixture(http: FakeHttpSender) -> Fixture {
    let fixture = Fixture::with_http(http);
    let mut health = fixture.draft(&fixture.health);
    health.url = "http://localhost/orders?id=1".into();
    fixture.save(health).unwrap();
    fixture
}

fn start(fixture: &Fixture, values: &[&str], delay_ms: u32) -> Command {
    Command::StartTries {
        collection_id: fixture.collection.clone(),
        settings: TrySettings {
            request_id: fixture.health.clone(),
            environment_id: Some(fixture.dev.clone()),
            place: TryPlace::Query { index: 0 },
            values: values.iter().map(|value| (*value).to_owned()).collect(),
            delay_ms,
        },
    }
}

#[tokio::test]
async fn sends_the_request_once_per_value_and_leaves_the_history_alone() {
    let long = "ä".repeat(KEPT_BODY);
    let http = FakeHttpSender::new()
        .reply(Ok(response(404, "text/plain", "")))
        .reply(Ok(response(200, "text/plain", &long)));
    let fixture = fixture(http);
    let mut events = fixture.app.subscribe();
    let ack = fixture.run(start(&fixture, &["7", "8"], 0));
    assert!(matches!(
        ack,
        CommandAck::CollectionRunStarted { total: 2, .. }
    ));

    let mut tried = Vec::new();
    loop {
        let event = timeout(Duration::from_secs(5), events.recv()).await;
        match event.expect("event within 5 s").unwrap() {
            AppEvent::ValueTried {
                result, outcome, ..
            } => {
                let RunResultOutcome::Response { status, .. } = result.outcome else {
                    panic!("{result:?}");
                };
                let RunOutcomeView::Completed(view) = outcome else {
                    panic!("{outcome:?}");
                };
                tried.push((result.iteration, status, view.body.truncated));
                assert!(view.body.text.len() <= KEPT_BODY);
            }
            AppEvent::CollectionRunFinished { stopped, .. } => {
                assert_eq!(stopped, None);
                break;
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(tried, [(1, 404, false), (2, 200, true)]);
    let sent: Vec<String> = fixture
        .http
        .sent()
        .iter()
        .map(|it| it.url.to_string())
        .collect();
    assert_eq!(
        sent,
        [
            "http://localhost/orders?id=7",
            "http://localhost/orders?id=8"
        ]
    );
    assert_eq!(fixture.history.entries().unwrap().len(), 0);
}

#[tokio::test]
async fn can_be_stopped_in_the_pause() {
    let http = FakeHttpSender::new().reply(Ok(response(200, "text/plain", "")));
    let fixture = fixture(http);
    let mut events = fixture.app.subscribe();
    let ack = fixture.run(start(&fixture, &["7", "8"], 60_000));
    let CommandAck::CollectionRunStarted {
        collection_run_id, ..
    } = ack
    else {
        panic!("{ack:?}");
    };
    loop {
        let event = timeout(Duration::from_secs(5), events.recv()).await;
        match event.expect("event within 5 s").unwrap() {
            AppEvent::ValueTried { .. } => {
                fixture.run(Command::CancelCollectionRun { collection_run_id });
            }
            AppEvent::CollectionRunFinished { stopped, .. } => {
                assert_eq!(stopped, Some(RunStop::Cancelled));
                break;
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(fixture.http.sent().len(), 1);
}

#[tokio::test]
async fn refuses_what_cannot_be_tried() {
    let fixture = fixture(FakeHttpSender::new());
    let error = fixture.fail(start(&fixture, &[], 0));
    assert_eq!(error, AppError::ValuesToTry);
    assert_eq!(error.user_text().args["max"], "1000");
    let many = vec!["1"; MAX_TRIED_VALUES + 1];
    assert_eq!(
        fixture.fail(start(&fixture, &many, 0)),
        AppError::ValuesToTry
    );

    let places = |request: &str| {
        fixture.app.query(Query::TryPlaces {
            collection_id: fixture.collection.clone(),
            request_id: request.into(),
        })
    };
    let Ok(QueryResult::TryPlaces { places: found }) = places(&fixture.health) else {
        panic!("no places");
    };
    assert_eq!(
        (found[0].name.as_str(), found[0].current.as_str()),
        ("id", "1")
    );
    assert_eq!(places(&fixture.auth), Err(AppError::UnknownItem));

    let mut health = fixture.draft(&fixture.health);
    health.url = "http://localhost/orders".into();
    fixture.save(health).unwrap();
    let error = fixture.fail(start(&fixture, &["7"], 0));
    assert_eq!(error, AppError::TryPlaceGone);
    assert_eq!(error.user_text().key, "error.try_place_gone");
    assert_eq!(fixture.http.sent().len(), 0);
}
