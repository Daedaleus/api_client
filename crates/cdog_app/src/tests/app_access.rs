use std::time::Duration;

use cdog_domain::exchange::Header;
use tokio::sync::broadcast;
use tokio::time::timeout;

use super::*;
use crate::command::{Command, Query};
use crate::ports::ScriptOutcome;
use crate::test_support::Fixture;
use crate::testing::{FakeHttpSender, FakeScriptRunner, response};
use crate::view::{OutgoingRequest, RunResultOutcome, ScriptsDraft};

fn reply(status: u16) -> cdog_domain::exchange::Response {
    response(status, "text/plain", "")
}

fn replies(statuses: &[u16]) -> FakeHttpSender {
    statuses.iter().fold(FakeHttpSender::new(), |http, status| {
        http.reply(Ok(reply(*status)))
    })
}

/// The fixture with a health URL and the role `Dev/Guest`, whose id is
/// returned.
fn with_guest(fixture: &Fixture) -> String {
    let mut health = fixture.draft(&fixture.health);
    health.url = "{{baseUrl}}/health".into();
    fixture.save(health).unwrap();
    fixture.run(Command::CreateEnvironment {
        collection_id: fixture.collection.clone(),
        name: "Guest".into(),
        parent_id: Some(fixture.dev.clone()),
    });
    let view = fixture.tree();
    let guest = view.environments.iter().find(|one| one.name == "Guest");
    guest.unwrap().id.clone()
}

fn settings(environments: &[&str]) -> ComparisonSettings {
    ComparisonSettings {
        environment_ids: environments.iter().map(|id| (*id).to_owned()).collect(),
        ..ComparisonSettings::default()
    }
}

struct Sent {
    request: String,
    environment: String,
    before: bool,
    status: Option<u16>,
}

async fn compare(fixture: &Fixture, settings: ComparisonSettings) -> Vec<Sent> {
    let mut events = fixture.app.subscribe();
    let ack = fixture.run(Command::StartComparison {
        collection_id: fixture.collection.clone(),
        settings,
    });
    let CommandAck::CollectionRunStarted { total, .. } = ack else {
        panic!("expected a started run, got {ack:?}");
    };
    let sent = follow(&mut events).await;
    assert_eq!(sent.len(), usize::try_from(total).unwrap());
    sent
}

async fn follow(events: &mut broadcast::Receiver<AppEvent>) -> Vec<Sent> {
    let mut sent = Vec::new();
    loop {
        let event = timeout(Duration::from_secs(5), events.recv());
        match event.await.expect("event within 5 s").expect("open") {
            AppEvent::ComparisonProgress {
                request_id,
                environment_id,
                before,
                result,
                ..
            } => sent.push(Sent {
                request: request_id,
                environment: environment_id,
                before,
                status: match result.outcome {
                    RunResultOutcome::Response { status, .. } => Some(status),
                    RunResultOutcome::Failed { .. } => None,
                },
            }),
            AppEvent::CollectionRunFinished { .. } => return sent,
            _ => {}
        }
    }
}

fn expect(fixture: &Fixture, before: Option<&str>, statuses: &[(&str, &str, Option<u16>)]) {
    fixture.run(Command::ExpectAccess {
        collection_id: fixture.collection.clone(),
        before_id: before.map(Into::into),
        statuses: statuses
            .iter()
            .map(|(request, environment, status)| ExpectedStatusView {
                request_id: (*request).into(),
                environment_id: (*environment).into(),
                status: *status,
            })
            .collect(),
    });
}

#[tokio::test]
async fn every_role_sends_the_requests_the_login_first() {
    let fixture = Fixture::with_http(replies(&[200, 200, 200, 403]));
    let guest = with_guest(&fixture);
    let sent = compare(
        &fixture,
        ComparisonSettings {
            before_id: Some(fixture.auth.clone()),
            read_only: true,
            ..settings(&[&fixture.dev, &guest])
        },
    )
    .await;
    let short: Vec<_> = sent
        .iter()
        .map(|one| (&*one.request, &*one.environment, one.before, one.status))
        .collect();
    assert_eq!(
        short,
        [
            (&*fixture.login, &*fixture.dev, true, Some(200)),
            (&*fixture.health, &*fixture.dev, false, Some(200)),
            (&*fixture.login, &*guest, true, Some(200)),
            (&*fixture.health, &*guest, false, Some(403)),
        ]
    );
}

#[tokio::test]
async fn reading_only_leaves_out_what_may_change_something() {
    let fixture = Fixture::with_http(replies(&[200]));
    with_guest(&fixture);
    let read_only = ComparisonSettings {
        read_only: true,
        ..settings(&[&fixture.dev])
    };
    let sent = compare(&fixture, read_only).await;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].request, fixture.health);
}

#[tokio::test]
async fn roles_share_neither_cookies_nor_variables_of_scripts() {
    let mut login = reply(200);
    let cookie = "session=dev; Path=/; Max-Age=3600000000";
    login.headers.push(Header::new("Set-Cookie", cookie));
    let http = FakeHttpSender::new()
        .reply(Ok(login))
        .reply(Ok(reply(200)))
        .reply(Ok(reply(200)))
        .reply(Ok(reply(200)));
    let scripts = FakeScriptRunner::new().result(Ok(ScriptOutcome {
        variables: vec![("token".into(), "of-dev".into())],
        ..ScriptOutcome::default()
    }));
    let fixture = Fixture::with_scripts(http, scripts);
    let guest = with_guest(&fixture);
    let mut request = fixture.draft(&fixture.login);
    request.scripts = ScriptsDraft {
        post_response: "env.set('token', 'x')".into(),
        ..ScriptsDraft::default()
    };
    fixture.save(request).unwrap();
    let mut health = fixture.draft(&fixture.health);
    health.url = "{{baseUrl}}/health?t={{token}}".into();
    fixture.save(health).unwrap();

    let sent = compare(&fixture, settings(&[&fixture.dev, &guest])).await;
    // The second role's login set no token, so its request cannot be sent
    // instead of using the first one's.
    let statuses: Vec<_> = sent.iter().map(|one| one.status).collect();
    assert_eq!(statuses[..3], [Some(200), Some(200), Some(200)]);
    assert_eq!(statuses[3], None);
    assert_eq!(fixture.http.sent()[1].url.query(), Some("t=of-dev"));
    let cookies = fixture.http.cookies_sent();
    assert_eq!(cookies, [None, Some("session=dev".into()), None]);

    // Nothing is left for the user's own requests, nor written to disk.
    let mut own = OutgoingRequest::get("https://dev.example.com/");
    own.context = Some(SendContext {
        collection_id: fixture.collection.clone(),
        request_id: None,
        environment_id: None,
        session: None,
    });
    assert_eq!(fixture.app.runtime_variables(&own), []);
    fixture.app.run_with_scripts(&own).await;
    assert_eq!(fixture.http.cookies_sent().last(), Some(&None));
}

#[tokio::test]
async fn a_comparison_can_be_stopped() {
    let fixture = Fixture::with_http(replies(&[200, 200, 200]));
    let guest = with_guest(&fixture);
    let mut events = fixture.app.subscribe();
    let ack = fixture.run(Command::StartComparison {
        collection_id: fixture.collection.clone(),
        settings: ComparisonSettings {
            delay_ms: 60_000,
            item_id: Some(fixture.health.clone()),
            ..settings(&[&fixture.dev, &guest])
        },
    });
    let CommandAck::CollectionRunStarted {
        collection_run_id,
        total,
    } = ack
    else {
        panic!("expected a started run");
    };
    assert_eq!(total, 2);
    fixture.run(Command::CancelCollectionRun { collection_run_id });
    assert!(follow(&mut events).await.len() < 2);
}

#[tokio::test]
async fn unknown_things_are_refused_before_anything_is_sent() {
    let fixture = Fixture::new();
    let unknown = ItemId::new().to_string();
    for settings in [
        settings(&[&unknown]),
        ComparisonSettings {
            before_id: Some(unknown.clone()),
            ..settings(&[&fixture.dev])
        },
    ] {
        let error = fixture.fail(Command::StartComparison {
            collection_id: fixture.collection.clone(),
            settings,
        });
        assert_eq!(error, AppError::UnknownItem);
    }
    let status = |request_id: &str, environment_id: &str| Command::ExpectAccess {
        collection_id: fixture.collection.clone(),
        before_id: None,
        statuses: vec![ExpectedStatusView {
            request_id: request_id.into(),
            environment_id: environment_id.into(),
            status: Some(200),
        }],
    };
    for command in [
        status(&unknown, &fixture.dev),
        status(&fixture.health, &unknown),
    ] {
        assert_eq!(fixture.fail(command), AppError::UnknownItem);
    }
}

#[tokio::test]
async fn expectations_are_kept_changed_and_forgotten() {
    let fixture = Fixture::new();
    let (health, dev) = (fixture.health.as_str(), fixture.dev.as_str());
    expect(&fixture, Some(&fixture.login), &[(health, dev, Some(200))]);
    expect(&fixture, Some(&fixture.login), &[(health, dev, Some(204))]);
    let query = || {
        let collection_id = fixture.collection.clone();
        match fixture
            .app
            .query(Query::ExpectedAccess { collection_id })
            .unwrap()
        {
            QueryResult::ExpectedAccess { access } => access,
            other => panic!("expected the expectations, got {other:?}"),
        }
    };
    let access = query();
    assert_eq!(access.before_id.as_ref(), Some(&fixture.login));
    assert_eq!(access.statuses.len(), 1);
    assert_eq!(access.statuses[0].status, Some(204));
    expect(&fixture, None, &[(health, dev, None)]);
    assert_eq!(query(), ExpectedAccessView::default());
}

#[tokio::test]
async fn a_check_sends_what_is_expected_and_finds_differences() {
    // Login and health as Dev, login and health as Guest.
    let fixture = Fixture::with_http(replies(&[200, 200, 500, 200]));
    let guest = with_guest(&fixture);
    let plan = AccessPlan::default();
    let check = |plan: AccessPlan| {
        let (app, collection) = (fixture.app.clone(), fixture.collection.clone());
        async move { app.check_access(&collection, &plan).await }
    };
    assert_eq!(check(plan.clone()).await, Err(AppError::NothingExpected));
    let (health, dev) = (fixture.health.as_str(), fixture.dev.as_str());
    expect(
        &fixture,
        Some(&fixture.login),
        &[(health, dev, Some(200)), (health, &guest, Some(403))],
    );

    let report = check(plan.clone()).await.unwrap();
    let short: Vec<_> = report
        .results
        .iter()
        .map(|one| (&*one.environment, one.expected, one.passed()))
        .collect();
    assert_eq!(
        short,
        [
            ("Dev", None, true),
            ("Dev", Some(200), true),
            ("Dev/Guest", None, false),
            ("Dev/Guest", Some(403), false),
        ]
    );
    assert_eq!((report.failed(), report.stopped), (2, None));

    let only_guest = AccessPlan {
        environments: vec!["Dev/Guest".into()],
        only: Some("Health".into()),
        ..AccessPlan::default()
    };
    assert_eq!(check(only_guest).await.unwrap().results.len(), 2);
    let elsewhere = AccessPlan {
        only: Some("Auth".into()),
        ..AccessPlan::default()
    };
    assert_eq!(check(elsewhere).await, Err(AppError::NothingExpected));
    let unknown = AccessPlan {
        environments: vec!["Prod".into()],
        ..AccessPlan::default()
    };
    assert!(matches!(
        check(unknown).await,
        Err(AppError::UnknownEnvironment(_))
    ));

    // Without its login a role would be checked as nobody.
    fixture.run(Command::DeleteItem {
        collection_id: fixture.collection.clone(),
        item_id: fixture.login.clone(),
    });
    assert_eq!(check(plan).await, Err(AppError::AccessBeforeGone));
}
