use cdog_domain::collection::ItemId;

use super::super::flow_host::{apply, technical};
use super::*;
use crate::ports::{
    FlowEntry, FlowEvent, FlowOverrides, FlowSend, FlowTest, ScriptError, ScriptOutcome,
};
use crate::test_support::Fixture;
use crate::testing::{FakeFlowStep, FakeHttpSender, FakeScriptRunner, response};
use crate::text::UserText;
use crate::text::keys;
use crate::view::RunResultOutcome;
use crate::view::{
    BodyDraft, FlowTestResult, FlowTimelineEvent, HeaderDraft, OutgoingRequest, RunOutcomeView,
};

fn pair(name: &str, value: &str) -> (String, String) {
    (name.into(), value.into())
}

fn send(path: &str) -> FlowSend {
    FlowSend {
        path: path.into(),
        ..FlowSend::default()
    }
}

fn entry(depth: u32, event: FlowEvent) -> FlowEntry {
    FlowEntry {
        depth,
        start_ms: 1,
        elapsed_ms: 2,
        event,
    }
}

/// The timeline in short: depth and what happened.
fn told(test: &FlowTestResult) -> Vec<(u32, String)> {
    let event = |event: &FlowTimelineEvent| match event {
        FlowTimelineEvent::Request { request } => request.path.clone(),
        FlowTimelineEvent::Step { name, .. } => name.clone(),
        FlowTimelineEvent::Check { text, .. } | FlowTimelineEvent::Log { text } => text.clone(),
        FlowTimelineEvent::Retry { attempt } => attempt.to_string(),
    };
    test.timeline
        .iter()
        .map(|entry| (entry.depth, event(&entry.event)))
        .collect()
}

/// A test that sent one request.
fn finish_sent(name: &str) -> FakeFlowStep {
    FakeFlowStep::Finish(FlowTest {
        name: name.into(),
        timeline: vec![entry(0, FlowEvent::Request)],
        ..FlowTest::default()
    })
}

fn finish(name: &str, failure: Option<&str>) -> FakeFlowStep {
    FakeFlowStep::Finish(FlowTest {
        name: name.into(),
        failure: failure.map(Into::into),
        timeline: vec![entry(
            0,
            FlowEvent::Log {
                text: format!("log of {name}"),
            },
        )],
        ..FlowTest::default()
    })
}

fn plan(environment: Option<&str>) -> FlowPlan {
    FlowPlan {
        environment: environment.map(Into::into),
        only: None,
        retries: 0,
    }
}

/// The fixture with one flow, `order`, that the fake runner plays.
fn fixture(http: FakeHttpSender, scripts: FakeScriptRunner) -> Fixture {
    let fixture = Fixture::with_scripts(http, scripts);
    fixture
        .store
        .add_flow(&fixture.root, "order", "source of order");
    reopen(&fixture);
    fixture
}

/// Reads the collection again, as the watcher does after a change on disk.
fn reopen(fixture: &Fixture) {
    fixture.run(crate::Command::OpenCollection {
        path: "shop".into(),
    });
}

fn ok(body: &str) -> FakeHttpSender {
    FakeHttpSender::new().reply(Ok(response(200, "text/plain", body)))
}

#[tokio::test]
async fn a_flow_sends_requests_and_reports_its_tests() {
    let overridden = FlowSend {
        overrides: FlowOverrides {
            variables: vec![pair("baseUrl", "https://other.example.com")],
            headers: vec![pair("X-Flow", "1")],
            body: Some("[1]".into()),
        },
        set: vec![
            pair("token", "t"),
            pair("baseUrl", "https://set.example.com"),
        ],
        ..send("Auth/Login")
    };
    let scripts = FakeScriptRunner::new().flow(
        vec![
            FakeFlowStep::Send(overridden),
            finish_sent("logs in"),
            finish("fails", Some("expected 1 to be 2 (line 3)")),
        ],
        Ok(()),
    );
    let fixture = fixture(ok("hello"), scripts);
    let report = fixture
        .app
        .run_flows(&fixture.collection, &plan(Some("Dev")))
        .await
        .unwrap();

    let job = &fixture.scripts.flow_jobs()[0];
    assert_eq!(job.source, "source of order");
    assert_eq!(job.variables, [pair("baseUrl", "https://dev.example.com")]);

    // The overrides are stronger than what `env.set` set, for this request.
    let sent = &fixture.http.sent()[0];
    assert_eq!(sent.url.as_str(), "https://other.example.com/login");
    assert!(
        sent.headers
            .iter()
            .any(|h| h.name == "X-Flow" && h.value == "1")
    );
    let reply = fixture.scripts.replies()[0].clone().unwrap();
    assert_eq!(
        (reply.response.status, reply.response.body.as_str()),
        (200, "hello")
    );
    assert_eq!(
        reply.variables,
        [
            pair("baseUrl", "https://set.example.com"),
            pair("token", "t")
        ]
    );

    let flow = &report.flows[0];
    assert_eq!((flow.name.as_str(), &flow.error), ("order", &None));
    assert_eq!(flow.tests[0].timeline.len(), 1);
    let FlowTimelineEvent::Request { request } = &flow.tests[0].timeline[0].event else {
        panic!("expected a request, got {:?}", flow.tests[0]);
    };
    assert_eq!(
        (request.path.as_str(), request.run_id),
        ("Auth/Login", None)
    );
    assert!(matches!(
        request.outcome,
        RunResultOutcome::Response { status: 200, .. }
    ));
    assert!(flow.tests[0].passed());
    assert_eq!(told(&flow.tests[1]), [(0, "log of fails".into())]);
    assert!(!flow.passed() && !report.passed());
}

#[tokio::test]
async fn a_request_that_fails_is_an_error_in_the_flow() {
    let scripts = FakeScriptRunner::new().flow(
        vec![
            FakeFlowStep::Send(send("Auth/Missing")),
            // Without the environment, Login's {{baseUrl}} is unknown.
            FakeFlowStep::Send(send("Auth/Login")),
            FakeFlowStep::Finish(FlowTest {
                timeline: vec![entry(0, FlowEvent::Request), entry(1, FlowEvent::Request)],
                ..FlowTest::default()
            }),
        ],
        Ok(()),
    );
    let fixture = fixture(FakeHttpSender::new(), scripts);
    let report = fixture
        .app
        .run_flows(&fixture.collection, &plan(None))
        .await
        .unwrap();
    let replies = fixture.scripts.replies();
    assert_eq!(
        replies[0],
        Err("no request \"Auth/Missing\" in this collection".into())
    );
    assert_eq!(
        replies[1],
        Err("\"Auth/Login\" failed: variable_unknown (baseUrl)".into())
    );
    // Only requests that exist are listed.
    assert_eq!(told(&report.flows[0].tests[0]), [(1, "Auth/Login".into())]);
    assert_eq!(fixture.http.sent(), []);
}

#[tokio::test]
async fn a_failing_script_of_a_request_is_an_error_in_the_flow() {
    let scripts = FakeScriptRunner::new()
        .result(Err(ScriptError::Failed("boom".into())))
        .flow(vec![FakeFlowStep::Send(send("Health"))], Ok(()));
    let fixture = fixture(ok(""), scripts);
    let mut health = fixture.draft(&fixture.health);
    health.url = "https://health.example.com".into();
    health.scripts.post_response = "throw 1".into();
    fixture.save(health).unwrap();
    fixture
        .app
        .run_flows(&fixture.collection, &plan(None))
        .await
        .unwrap();
    assert_eq!(
        fixture.scripts.replies(),
        [Err("\"Health\" failed: script_post_response (boom)".into())]
    );
}

#[tokio::test]
async fn data_files_are_read_only_next_to_the_flow() {
    let names = [
        "users.csv",
        "../users.csv",
        "a/users.csv",
        "C:users.csv",
        "..",
        "",
        "users.txt",
    ];
    let steps = names.map(|name| FakeFlowStep::DataFile(name.into()));
    let retried = FakeFlowStep::Finish(FlowTest {
        retried: vec!["first".into()],
        ..FlowTest::default()
    });
    let scripts =
        FakeScriptRunner::new().flow(steps.into_iter().chain([retried]).collect(), Ok(()));
    let fixture = fixture(FakeHttpSender::new(), scripts);
    let folder = fixture.root.join("flows");
    fixture
        .store
        .add_file(folder.join("users.csv"), "name,age\nAda,36\n");
    let plan = FlowPlan {
        retries: 2,
        ..plan(None)
    };
    let report = fixture.app.run_flows(&fixture.collection, &plan).await;
    assert_eq!(report.unwrap().flows[0].tests[0].retried, ["first"]);
    assert_eq!(fixture.scripts.flow_jobs()[0].retries, 2);

    let data = fixture.scripts.data();
    assert_eq!(
        data[0],
        Ok(vec![vec![pair("name", "Ada"), pair("age", "36")]])
    );
    for refused in &data[1..6] {
        let message = refused.as_ref().unwrap_err();
        assert!(message.contains("is not the name of a file"), "{message}");
    }
    assert!(data[6].as_ref().unwrap_err().starts_with("\"users.txt\": "));
}

/// What one flow sets, scripts and the next flow see.
#[tokio::test]
async fn variables_go_on_and_a_broken_flow_does_not_stop_the_next() {
    let mut last = FlowTest::default();
    last.set.push(pair("id", "7"));
    let scripts = FakeScriptRunner::new()
        .flow(
            vec![FakeFlowStep::Finish(last)],
            Err(ScriptError::TimedOut { seconds: 5 }),
        )
        .flow(vec![finish("b", None)], Ok(()));
    let fixture = fixture(FakeHttpSender::new(), scripts);
    fixture.store.add_flow(&fixture.root, "second", "");
    reopen(&fixture);
    let report = fixture
        .app
        .run_flows(&fixture.collection, &plan(None))
        .await
        .unwrap();
    let error = report.flows[0].error.as_ref().unwrap();
    assert_eq!(error.key, keys::FLOW);
    assert_eq!(report.flows[0].tests.len(), 1);
    assert!(!report.flows[0].passed());
    assert!(report.flows[1].passed());
    assert_eq!(fixture.scripts.flow_jobs()[1].variables, [pair("id", "7")]);
}

#[tokio::test]
async fn only_runs_the_named_flow_and_reports_what_is_missing() {
    let fixture = fixture(FakeHttpSender::new(), FakeScriptRunner::new());
    fixture.store.add_flow(&fixture.root, "second", "");
    reopen(&fixture);
    let run = async |environment: Option<&str>, only: &str| {
        let plan = FlowPlan {
            only: Some(only.into()),
            ..plan(environment)
        };
        fixture.app.run_flows(&fixture.collection, &plan).await
    };
    let report = run(None, "second").await.unwrap();
    assert_eq!(report.flows.len(), 1);
    assert_eq!(report.flows[0].name, "second");

    let error = run(None, "third").await.unwrap_err();
    assert_eq!(error.user_text().key, keys::UNKNOWN_FLOW);
    let error = run(Some("Nowhere"), "second").await.unwrap_err();
    assert!(matches!(error, AppError::UnknownEnvironment(_)));
    let unknown = ItemId::new().to_string();
    assert!(fixture.app.run_flows(&unknown, &plan(None)).await.is_err());

    let empty = Fixture::new();
    let error = empty.app.run_flows(&empty.collection, &plan(None)).await;
    assert_eq!(error.unwrap_err().user_text().key, keys::NO_FLOWS);
}

#[test]
fn a_body_replaces_the_saved_one() {
    let overrides = |body: &str| FlowOverrides {
        body: Some(body.into()),
        ..FlowOverrides::default()
    };
    let mut outgoing = OutgoingRequest::get("x");
    apply(&mut outgoing, overrides("{}"));
    assert_eq!(
        outgoing.body,
        BodyDraft::Json {
            content: "{}".into()
        }
    );
    outgoing.body = BodyDraft::Text {
        content: "a".into(),
    };
    outgoing.headers.push(HeaderDraft {
        name: "x-a".into(),
        value: "old".into(),
        enabled: true,
    });
    apply(
        &mut outgoing,
        FlowOverrides {
            headers: vec![pair("X-A", "new")],
            ..overrides("b")
        },
    );
    assert_eq!(
        outgoing.body,
        BodyDraft::Text {
            content: "b".into()
        }
    );
    assert_eq!(outgoing.headers.len(), 1);
    assert_eq!(outgoing.headers[0].value, "new");
    assert_eq!(technical(&UserText::new("error.timeout")), "timeout");
}

#[tokio::test]
async fn the_timeline_keeps_the_order_and_the_app_gets_each_response() {
    let step = FlowEvent::Step {
        name: "signs in".into(),
        failure: Some("no".into()),
    };
    let check = FlowEvent::Check {
        text: "expected 1 to be 1".into(),
        passed: true,
    };
    let test = FlowTest {
        timeline: vec![
            entry(0, step),
            entry(1, FlowEvent::Request),
            entry(1, check),
            entry(0, FlowEvent::Retry { attempt: 2 }),
        ],
        ..FlowTest::default()
    };
    let scripts = FakeScriptRunner::new()
        .result(Ok(ScriptOutcome {
            logs: vec!["from the script".into()],
            ..ScriptOutcome::default()
        }))
        .flow(
            vec![
                FakeFlowStep::Send(send("Health")),
                FakeFlowStep::Finish(test),
            ],
            Ok(()),
        );
    let fixture = fixture(ok("fine"), scripts);
    let mut health = fixture.draft(&fixture.health);
    health.url = "https://health.example.com".into();
    health.scripts.post_response = "log()".into();
    fixture.save(health).unwrap();
    let mut events = fixture.app.subscribe();
    fixture.run(crate::Command::StartFlowRun {
        collection_id: fixture.collection.clone(),
        environment_id: None,
        name: None,
    });
    let mut event = events.recv().await.unwrap();
    // Sent requests are also in the history.
    while matches!(event, AppEvent::HistoryChanged { .. }) {
        event = events.recv().await.unwrap();
    }
    let AppEvent::FlowRequestSent {
        run_id,
        request_id,
        outcome,
        ..
    } = event
    else {
        panic!("expected the response first, got {event:?}");
    };
    assert_eq!(request_id, fixture.health);
    assert!(
        matches!(outcome, RunOutcomeView::Completed { .. }),
        "{outcome:?}"
    );
    let AppEvent::FlowFinished { result, .. } = events.recv().await.unwrap() else {
        panic!("expected the flow");
    };
    let test = &result.tests[0];
    assert_eq!(
        told(test),
        [
            (0, "signs in".into()),
            (1, "Health".into()),
            (2, "from the script".into()),
            (1, "expected 1 to be 1".into()),
            (0, "2".into()),
        ]
    );
    let FlowTimelineEvent::Request { request } = &test.timeline[1].event else {
        panic!("expected a request, got {test:?}");
    };
    assert_eq!(request.run_id, Some(run_id));
}

#[tokio::test]
async fn a_run_in_the_app_reports_each_flow_and_its_end() {
    let scripts = FakeScriptRunner::new().flow(vec![finish("a", None)], Ok(()));
    let fixture = fixture(FakeHttpSender::new(), scripts);
    fixture.store.add_flow(&fixture.root, "second", "");
    let mut events = fixture.app.subscribe();
    let ack = fixture.run(crate::Command::StartFlowRun {
        collection_id: fixture.collection.clone(),
        environment_id: Some(fixture.dev.clone()),
        name: None,
    });
    let CommandAck::CollectionRunStarted {
        collection_run_id: id,
        total: 2,
    } = ack
    else {
        panic!("expected a run of two flows, got {ack:?}");
    };
    for name in ["order", "second"] {
        let event = events.recv().await.unwrap();
        assert!(
            matches!(&event, AppEvent::FlowFinished { collection_run_id, result }
                if *collection_run_id == id && result.name == name && result.passed()),
            "{event:?}"
        );
    }
    assert_eq!(
        events.recv().await.unwrap(),
        AppEvent::CollectionRunFinished {
            collection_run_id: id,
            stopped: None
        }
    );
    // Cancelled before the first flow could start.
    let ack = fixture.run(crate::Command::StartFlowRun {
        collection_id: fixture.collection.clone(),
        environment_id: None,
        name: Some("second".into()),
    });
    let CommandAck::CollectionRunStarted {
        collection_run_id, ..
    } = ack
    else {
        panic!("expected a run, got {ack:?}");
    };
    fixture.run(crate::Command::CancelCollectionRun { collection_run_id });
    assert_eq!(
        events.recv().await.unwrap(),
        AppEvent::CollectionRunFinished {
            collection_run_id,
            stopped: Some(RunStop::Cancelled)
        }
    );
}
