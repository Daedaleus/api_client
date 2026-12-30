use std::time::Duration;

use super::*;
use crate::command::Command;
use crate::event::AppEvent;
use crate::ports::{StoreError, StoreErrorKind};
use crate::test_support::{Fixture, changed};
use crate::testing::{FakeHttpSender, response};
use crate::text::keys;
use crate::view::{BodyDraft, EnvironmentDraft, VariableDraft};

fn send(fixture: &Fixture, url: &str, environment: Option<&str>) -> Result<CommandAck, AppError> {
    fixture.app.execute(Command::SendRequest {
        request: crate::view::OutgoingRequest {
            overrides: Vec::new(),
            transport: crate::view::TransportDraft::default(),
            path_params: Vec::new(),
            certificate_check: crate::view::CertificateCheckView::Inherit,
            scripts: crate::view::ScriptsDraft::default(),
            method: "GET".into(),
            url: url.into(),
            headers: Vec::new(),
            body: BodyDraft::None,
            variables: Vec::new(),
            auth: crate::view::AuthDraft::Inherit,
            context: Some(SendContext {
                session: None,
                collection_id: fixture.collection.clone(),
                request_id: None,
                environment_id: environment.map(Into::into),
            }),
        },
    })
}

fn dev(fixture: &Fixture) -> EnvironmentDraft {
    fixture.tree().environments[0].clone()
}

#[tokio::test]
async fn the_tree_lists_the_environments() {
    let fixture = Fixture::new();
    let environments = fixture.tree().environments;
    assert_eq!(environments.len(), 1);
    assert_eq!(environments[0].name, "Dev");
    assert_eq!(
        environments[0].variables,
        [VariableDraft {
            name: "baseUrl".into(),
            value: "https://dev.example.com".into(),
            enabled: true,
            secret: false,
        }]
    );
    assert!(!environments[0].read_only);
}

#[tokio::test]
async fn sending_resolves_variables_from_the_chosen_environment() {
    let fixture =
        Fixture::with_http(FakeHttpSender::new().reply(Ok(response(200, "text/plain", ""))));
    let mut events = fixture.app.subscribe();
    send(&fixture, "{{baseUrl}}/health", Some(&fixture.dev)).unwrap();
    // The run finishes once the request went out.
    let event = tokio::time::timeout(Duration::from_secs(5), events.recv())
        .await
        .expect("run finishes within 5 s")
        .expect("channel open");
    // Recorded in the history right after sending, before the run ends.
    assert!(matches!(event, AppEvent::HistoryChanged { error: None }));
    assert_eq!(
        fixture.http.sent()[0].url.as_str(),
        "https://dev.example.com/health"
    );
}

#[tokio::test]
async fn placeholders_without_environment_or_value_are_refused() {
    let fixture = Fixture::new();
    let error = send(&fixture, "{{baseUrl}}/health", None).unwrap_err();
    assert_eq!(error.user_text().key, keys::VARIABLE_UNKNOWN);
    let error = send(&fixture, "{{other}}/health", Some(&fixture.dev)).unwrap_err();
    assert_eq!(error.user_text().args["name"], "other");
    let error = send(&fixture, "x.example", Some(&fixture.health)).unwrap_err();
    assert_eq!(error, AppError::UnknownItem);
    assert_eq!(fixture.http.sent().len(), 0);
}

#[tokio::test]
async fn environments_can_be_created_saved_and_deleted() {
    let fixture = Fixture::new();
    let (tree, created) = changed(fixture.run(Command::CreateEnvironment {
        collection_id: fixture.collection.clone(),
        name: " Staging ".into(),
        parent_id: None,
    }));
    let staging = created.unwrap();
    assert_eq!(tree.environments.len(), 2);
    assert!(
        tree.environments
            .iter()
            .any(|e| e.id == staging && e.name == "Staging")
    );

    let mut draft = dev(&fixture);
    draft.name = "Development".into();
    draft.variables.push(VariableDraft {
        name: "token".into(),
        value: "abc".into(),
        enabled: false,
        secret: false,
    });
    fixture.run(Command::SaveEnvironment {
        collection_id: fixture.collection.clone(),
        environment: draft.clone(),
    });
    let saved = &fixture.store.environments(&fixture.root)[0];
    assert_eq!(saved.name, "Development");
    assert_eq!(saved.variables.len(), 2);

    let (tree, _) = changed(fixture.run(Command::DeleteItem {
        collection_id: fixture.collection.clone(),
        item_id: staging,
    }));
    assert_eq!(tree.environments.len(), 1);
}

#[tokio::test]
async fn invalid_and_read_only_environments_are_refused() {
    let fixture = Fixture::new();
    let save = |environment: EnvironmentDraft| {
        fixture.app.execute(Command::SaveEnvironment {
            collection_id: fixture.collection.clone(),
            environment,
        })
    };
    let unnamed = EnvironmentDraft {
        name: " ".into(),
        ..dev(&fixture)
    };
    assert_eq!(save(unnamed).unwrap_err(), AppError::EmptyName);
    let unknown = EnvironmentDraft {
        id: fixture.health.clone(),
        ..dev(&fixture)
    };
    assert_eq!(save(unknown).unwrap_err(), AppError::UnknownItem);
    assert_eq!(
        fixture.fail(Command::CreateEnvironment {
            collection_id: fixture.collection.clone(),
            name: String::new(),
            parent_id: None,
        }),
        AppError::EmptyName
    );

    fixture.store.mark_read_only(fixture.dev.parse().unwrap());
    let error = save(dev(&fixture)).unwrap_err();
    assert_eq!(error.user_text().key, keys::STORE_READ_ONLY);
    assert!(dev(&fixture).read_only);

    fixture.store.fail_next(StoreError {
        kind: StoreErrorKind::Io,
        path: "shop".into(),
        detail: "disk full".into(),
    });
    let error = fixture.fail(Command::CreateEnvironment {
        collection_id: fixture.collection.clone(),
        name: "x".into(),
        parent_id: None,
    });
    assert_eq!(error.user_text().key, keys::STORE_IO);
}

#[tokio::test]
async fn variables_requests_expect_are_listed_without_those_flows_set() {
    let fixture = Fixture::new();
    let (_, created) = changed(fixture.run(Command::CreateRequest {
        collection_id: fixture.collection.clone(),
        parent_id: fixture.collection.clone(),
        name: "Order".into(),
    }));
    let id = created.unwrap();
    let QueryResult::Request { mut request } = fixture
        .app
        .query(crate::command::Query::Request {
            collection_id: fixture.collection.clone(),
            request_id: id.clone(),
        })
        .unwrap()
    else {
        panic!("no request");
    };
    request.url = "{{shop}}/orders/{{orderId}}".into();
    fixture.run(Command::SaveRequest {
        collection_id: fixture.collection.clone(),
        request,
    });
    let uses = || {
        let answer = fixture.app.query(crate::command::Query::VariableUses {
            collection_id: fixture.collection.clone(),
        });
        let Ok(QueryResult::VariableUses { uses }) = answer else {
            panic!("no uses: {answer:?}");
        };
        uses.into_iter()
            .filter(|variable| variable.request_ids.contains(&id))
            .map(|variable| variable.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(uses(), ["orderId", "shop"]);
    fixture.run(Command::CreateFlow {
        collection_id: fixture.collection.clone(),
        name: "order".into(),
        source: "env.set('orderId', '7');".into(),
    });
    assert_eq!(uses(), ["shop"]);
}

/// Creates an environment below `parent` with one variable; returns its id.
fn below(fixture: &Fixture, parent: &str, name: &str, variable: VariableDraft) -> String {
    let (tree, created) = changed(fixture.run(Command::CreateEnvironment {
        collection_id: fixture.collection.clone(),
        name: name.into(),
        parent_id: Some(parent.into()),
    }));
    let id = created.unwrap();
    let mut draft = tree
        .environments
        .into_iter()
        .find(|environment| environment.id == id)
        .unwrap();
    assert_eq!(draft.parent_id.as_deref(), Some(parent));
    draft.variables.push(variable);
    fixture.run(Command::SaveEnvironment {
        collection_id: fixture.collection.clone(),
        environment: draft,
    });
    id
}

fn variable(name: &str, value: &str, secret: bool) -> VariableDraft {
    VariableDraft {
        name: name.into(),
        value: value.into(),
        enabled: true,
        secret,
    }
}

/// Sends in `environment` and returns the URL that went out.
async fn sent_url(fixture: &Fixture, url: &str, environment: &str) -> String {
    let mut events = fixture.app.subscribe();
    send(fixture, url, Some(environment)).unwrap();
    tokio::time::timeout(Duration::from_secs(5), events.recv())
        .await
        .expect("run finishes within 5 s")
        .expect("channel open");
    fixture.http.sent().last().unwrap().url.to_string()
}

#[tokio::test]
async fn a_sub_environment_takes_over_and_overrides_variables() {
    let http = FakeHttpSender::new()
        .reply(Ok(response(200, "text/plain", "")))
        .reply(Ok(response(200, "text/plain", "")));
    let fixture = Fixture::with_http(http);
    let mut stage = dev(&fixture);
    stage.variables.push(variable("key", "st4ge", true));
    stage.variables.push(variable("user", "nobody", false));
    fixture.run(Command::SaveEnvironment {
        collection_id: fixture.collection.clone(),
        environment: stage,
    });
    let customer = below(
        &fixture,
        &fixture.dev,
        "Customer",
        variable("user", "carl", false),
    );
    let url = "{{baseUrl}}/{{user}}?key={{key}}";
    assert_eq!(
        sent_url(&fixture, url, &customer).await,
        "https://dev.example.com/carl?key=st4ge"
    );
    assert_eq!(
        sent_url(&fixture, url, &fixture.dev).await,
        "https://dev.example.com/nobody?key=st4ge"
    );
}

#[tokio::test]
async fn sub_environments_protect_what_they_belong_to() {
    let fixture = Fixture::new();
    let customer = below(
        &fixture,
        &fixture.dev,
        "Customer",
        variable("user", "carl", false),
    );
    let delete = |id: &str| {
        fixture.app.execute(Command::DeleteItem {
            collection_id: fixture.collection.clone(),
            item_id: id.into(),
        })
    };
    assert_eq!(
        delete(&fixture.dev).unwrap_err().user_text().key,
        keys::ENVIRONMENT_IN_USE
    );

    let error = fixture.fail(Command::SaveEnvironment {
        collection_id: fixture.collection.clone(),
        environment: EnvironmentDraft {
            parent_id: Some(customer.clone()),
            ..dev(&fixture)
        },
    });
    assert_eq!(error.user_text().key, keys::ENVIRONMENT_CYCLE);

    delete(&customer).unwrap();
    delete(&fixture.dev).unwrap();
    assert_eq!(
        fixture.fail(Command::CreateEnvironment {
            collection_id: fixture.collection.clone(),
            name: "Customer".into(),
            parent_id: Some(customer),
        }),
        AppError::UnknownItem
    );
}
