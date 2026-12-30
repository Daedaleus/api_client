use std::time::Duration;

use cdog_domain::protocol::header;

use super::*;
use crate::command::{Command, Query, QueryResult};
use crate::ports::{StoreError, StoreErrorKind};
use crate::test_support::Fixture;
use crate::testing::{FakeHttpSender, FakeVault, response};
use crate::text::keys;
use crate::view::{AuthDraft, BodyDraft, OutgoingRequest, SendContext, VariableDraft};

const URL: &str = "https://shop.example/openapi.json";
const DESCRIPTION: &str = r#"{"openapi": "3.0.4", "info": {"title": "Shop"},
    "servers": [{"url": "/api"}], "paths": {"/pet": {"get": {}}}}"#;

fn secret(name: &str, value: &str) -> VariableDraft {
    VariableDraft {
        name: name.into(),
        value: value.into(),
        enabled: true,
        secret: true,
    }
}

fn save(
    fixture: &Fixture,
    item: &str,
    variables: Vec<VariableDraft>,
) -> Result<CommandAck, AppError> {
    fixture.app.execute(Command::SaveDefaults {
        transport: crate::view::TransportDraft::default(),
        scripts: crate::view::ScriptsDraft::default(),
        certificate_check: crate::view::CertificateCheckView::Inherit,
        collection_id: fixture.collection.clone(),
        item_id: item.into(),
        variables,
        auth: AuthDraft::Inherit,
        docs: String::new(),
    })
}

fn save_request(fixture: &Fixture, id: &str, variables: Vec<VariableDraft>) {
    let mut draft = fixture.draft(id);
    draft.variables = variables;
    fixture.save(draft).unwrap();
}

/// One secret each for the collection, the folder `Auth` and `Login`.
fn with_secrets(fixture: &Fixture) {
    save(fixture, &fixture.collection, vec![secret("shared", "c0ll")]).unwrap();
    save(fixture, &fixture.auth, vec![secret("team", "f0ld")]).unwrap();
    save_request(fixture, &fixture.login, vec![secret("own", "r3q")]);
}

/// The decrypted entries of the collection's file.
fn entries(fixture: &Fixture) -> SecretValues {
    match fixture.store.collection_secrets(&fixture.root) {
        Some(data) => FakeVault::default().decrypt(&data).unwrap(),
        None => SecretValues::new(),
    }
}

fn lock_out(fixture: &Fixture) -> Vec<u8> {
    let theirs = FakeVault::seal(&SecretValues::new(), &["age1other"]);
    fixture
        .store
        .set_collection_secrets(&fixture.root, theirs.clone());
    theirs
}

fn outgoing(
    fixture: &Fixture,
    request: &str,
    url: &str,
    own: Vec<VariableDraft>,
) -> OutgoingRequest {
    OutgoingRequest {
        overrides: Vec::new(),
        transport: crate::view::TransportDraft::default(),
        path_params: Vec::new(),
        certificate_check: crate::view::CertificateCheckView::Inherit,
        scripts: crate::view::ScriptsDraft::default(),
        method: "GET".into(),
        url: url.into(),
        headers: Vec::new(),
        body: BodyDraft::None,
        variables: own,
        auth: AuthDraft::Inherit,
        context: Some(SendContext {
            session: None,
            collection_id: fixture.collection.clone(),
            request_id: Some(request.into()),
            environment_id: None,
        }),
    }
}

async fn sent(fixture: &Fixture, request: &str, url: &str, own: Vec<VariableDraft>) -> String {
    let mut events = fixture.app.subscribe();
    let request = outgoing(fixture, request, url, own);
    fixture
        .app
        .execute(Command::SendRequest { request })
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), events.recv())
        .await
        .expect("run finishes")
        .expect("channel open");
    fixture.http.sent().last().unwrap().url.to_string()
}

fn replies(count: usize) -> FakeHttpSender {
    (0..count).fold(FakeHttpSender::new(), |fake, _| {
        fake.reply(Ok(response(200, "text/plain", "")))
    })
}

const ALL: &str = "http://x/{{shared}}/{{team}}/{{own}}";

#[tokio::test]
async fn secrets_of_every_level_are_stored_encrypted_and_used_for_sending() {
    let fixture = Fixture::with_http(replies(2));
    with_secrets(&fixture);
    // Neither the files nor the interface get a value.
    assert_eq!(fixture.tree().variables, [secret("shared", "")]);
    let stored = fixture.store.collection(&fixture.root);
    assert_eq!(stored.variables[0].value, "");
    let own = fixture.draft(&fixture.login).variables;
    assert_eq!(own, [secret("own", "")]);
    assert_eq!(
        entries(&fixture).into_values().collect::<Vec<_>>().len(),
        3,
        "all in one file"
    );

    let login = fixture.login.clone();
    assert_eq!(
        sent(&fixture, &login, ALL, own).await,
        "http://x/c0ll/f0ld/r3q"
    );
    // A value typed but not saved yet counts at once.
    let typed = vec![secret("own", "new")];
    assert_eq!(
        sent(&fixture, &login, ALL, typed).await,
        "http://x/c0ll/f0ld/new"
    );
}

#[tokio::test]
async fn secret_values_are_masked() {
    let fixture = Fixture::new();
    with_secrets(&fixture);
    let own = fixture.draft(&fixture.login).variables;
    let request = outgoing(&fixture, &fixture.login, ALL, own);
    let prepared = fixture.app.prepare(&request).unwrap();
    let masked = prepared.masking.text("c0ll f0ld r3q visible");
    assert!(!masked.contains("c0ll") && !masked.contains("f0ld") && !masked.contains("r3q"));
    assert!(masked.contains("visible"));
}

#[tokio::test]
async fn unchanged_secrets_are_kept_and_not_rewritten() {
    let fixture = Fixture::new();
    with_secrets(&fixture);
    let before = fixture.store.collection_secrets(&fixture.root);
    save_request(&fixture, &fixture.login, vec![secret("own", "")]);
    assert_eq!(fixture.store.collection_secrets(&fixture.root), before);

    // Removing one leaves the others alone.
    save(&fixture, &fixture.auth, Vec::new()).unwrap();
    let left: Vec<_> = entries(&fixture).into_values().collect();
    assert_eq!(left.len(), 2);
    assert!(!left.contains(&"f0ld".to_owned()));
}

#[tokio::test]
async fn entries_of_deleted_items_go_with_the_next_change_unless_a_file_is_broken() {
    let fixture = Fixture::new();
    with_secrets(&fixture);
    let delete = Command::DeleteItem {
        collection_id: fixture.collection.clone(),
        item_id: fixture.auth.clone(),
    };
    fixture.app.execute(delete).unwrap();
    assert_eq!(entries(&fixture).len(), 3, "deleting asks for no key");
    save(&fixture, &fixture.collection, vec![secret("shared", "2")]).unwrap();
    assert_eq!(entries(&fixture).into_values().collect::<Vec<_>>(), ["2"]);

    let fixture = Fixture::new();
    with_secrets(&fixture);
    let delete = Command::DeleteItem {
        collection_id: fixture.collection.clone(),
        item_id: fixture.auth.clone(),
    };
    fixture.app.execute(delete).unwrap();
    fixture.store.add_problem(StoreError {
        kind: StoreErrorKind::Damaged,
        path: "broken.toml".into(),
        detail: "?".into(),
    });
    save(&fixture, &fixture.collection, vec![secret("shared", "2")]).unwrap();
    assert_eq!(entries(&fixture).len(), 3);
}

#[tokio::test]
async fn copies_get_the_secrets_of_their_originals() {
    let fixture = Fixture::with_http(replies(1));
    with_secrets(&fixture);
    let copy = |item: &str| Command::DuplicateItem {
        collection_id: fixture.collection.clone(),
        item_id: item.into(),
        name: "Copy".into(),
    };
    fixture.app.execute(copy(&fixture.auth)).unwrap();
    assert_eq!(entries(&fixture).len(), 5, "folder and request in it");

    // Without the key a copy is still made, just without the value.
    let theirs = lock_out(&fixture);
    fixture.app.execute(copy(&fixture.login)).unwrap();
    assert_eq!(
        fixture.store.collection_secrets(&fixture.root),
        Some(theirs)
    );
}

#[tokio::test]
async fn without_the_key_only_requests_that_need_a_secret_stop() {
    let fixture = Fixture::with_http(replies(1));
    with_secrets(&fixture);
    let theirs = lock_out(&fixture);
    let login = fixture.login.clone();
    assert_eq!(
        sent(&fixture, &login, "http://x/plain", Vec::new()).await,
        "http://x/plain"
    );
    for (url, name) in [("http://x/{{team}}", "team"), ("http://x/{{own}}", "own")] {
        let request = outgoing(&fixture, &login, url, vec![secret("own", "")]);
        let error = fixture.app.prepare(&request).unwrap_err();
        assert_eq!(error.user_text().key, keys::SECRET_UNAVAILABLE);
        assert_eq!(error.user_text().args["name"], name);
    }
    // Neither new values nor new recipients replace what is not readable.
    let error = save(&fixture, &fixture.auth, vec![secret("team", "x")]).unwrap_err();
    assert_eq!(error, AppError::Secret(SecretError::NoKey));
    let set = Command::SetRecipients {
        collection_id: fixture.collection.clone(),
        recipients: vec!["age1me".into(), "age1team".into()],
    };
    let error = fixture.app.execute(set).unwrap_err();
    assert_eq!(
        error.user_text().key,
        keys::SECRET_COLLECTION_NOT_REENCRYPTED
    );
    assert_eq!(
        fixture.store.collection_secrets(&fixture.root),
        Some(theirs)
    );
}

#[tokio::test]
async fn new_recipients_can_read_the_secrets_of_the_collection() {
    let fixture = Fixture::new();
    with_secrets(&fixture);
    let set = Command::SetRecipients {
        collection_id: fixture.collection.clone(),
        recipients: vec!["age1me".into(), "age1team".into()],
    };
    fixture.app.execute(set).unwrap();
    let data = fixture.store.collection_secrets(&fixture.root).unwrap();
    let theirs = FakeVault::with_key("age1team").decrypt(&data).unwrap();
    assert_eq!(theirs, entries(&fixture));
}

#[tokio::test]
async fn a_secret_of_an_unsaved_request_without_value_is_reported() {
    let fixture = Fixture::new();
    let mut request = outgoing(&fixture, "", "http://x/{{own}}", vec![secret("own", "")]);
    request.context = None;
    let error = fixture.app.prepare(&request).unwrap_err();
    assert_eq!(error.user_text().key, keys::SECRET_UNAVAILABLE);
    request.variables = vec![secret("own", "typed")];
    assert!(fixture.app.prepare(&request).is_ok());
}

// --- Login of the import source ---------------------------------------------

fn alice(remember: bool) -> LoginView {
    LoginView {
        username: "alice".into(),
        password: "wonder".into(),
        remember,
    }
}

fn description() -> FakeHttpSender {
    let answer = || Ok(response(200, "application/json", DESCRIPTION));
    (0..6).fold(FakeHttpSender::new(), |fake, _| fake.reply(answer()))
}

/// Id of the collection imported with `login`.
async fn import(fixture: &Fixture, login: &LoginView) -> String {
    let ack = fixture.app.import_from_url(URL, Some(login)).await.unwrap();
    let CommandAck::CollectionImported { collection, .. } = ack else {
        panic!("expected an import, got {ack:?}");
    };
    collection.id
}

fn is_remembered(fixture: &Fixture, id: &str) -> bool {
    let query = Query::Recipients {
        collection_id: id.into(),
    };
    let QueryResult::Recipients { recipients } = fixture.app.query(query).unwrap() else {
        panic!("expected recipients");
    };
    recipients.source_login
}

fn last_login(fixture: &Fixture) -> Option<String> {
    let request = fixture.http.sent().pop().unwrap();
    let header = |name: &str| name == header::AUTHORIZATION;
    let found = request.headers.into_iter().find(|h| header(&h.name));
    found.map(|header| header.value)
}

#[tokio::test]
async fn a_remembered_login_is_used_for_updates_from_the_same_server_only() {
    let fixture = Fixture::with_http(description());
    let id = import(&fixture, &alice(true)).await;
    let entered = last_login(&fixture);
    assert!(entered.is_some());
    assert!(is_remembered(&fixture, &id));

    let app = &fixture.app;
    app.check_update_from_url(&id, URL, None).await.unwrap();
    assert_eq!(last_login(&fixture), entered);
    for other in [
        "https://evil.example/openapi.json",
        "http://shop.example/openapi.json",
        "https://shop.example:8443/openapi.json",
    ] {
        app.check_update_from_url(&id, other, None).await.unwrap();
        assert_eq!(last_login(&fixture), None, "{other}");
    }

    let forget = Command::ForgetSourceLogin {
        collection_id: id.clone(),
    };
    app.execute(forget.clone()).unwrap();
    assert!(!is_remembered(&fixture, &id));
    app.execute(forget).unwrap();
}

#[tokio::test]
async fn an_update_remembers_or_forgets_the_login_when_it_is_written() {
    let fixture = Fixture::with_http(description());
    let id = import(&fixture, &alice(false)).await;
    assert!(!is_remembered(&fixture, &id));
    let apply = || Command::ApplyUpdate {
        collection_id: id.clone(),
        taken: Vec::new(),
    };

    for remember in [true, false] {
        let login = alice(remember);
        let check = fixture.app.check_update_from_url(&id, URL, Some(&login));
        check.await.unwrap();
        assert_eq!(is_remembered(&fixture, &id), !remember, "only compared");
        fixture.app.execute(apply()).unwrap();
        assert_eq!(is_remembered(&fixture, &id), remember);
    }
}

#[tokio::test]
async fn a_login_that_cannot_be_decrypted_counts_as_none() {
    let fixture = Fixture::with_http(description());
    lock_out(&fixture);
    let id = fixture.collection.clone();
    assert!(!is_remembered(&fixture, &id));
    fixture
        .app
        .check_update_from_url(&id, URL, None)
        .await
        .unwrap();
    assert_eq!(last_login(&fixture), None);
}
