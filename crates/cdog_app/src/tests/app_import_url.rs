use cdog_domain::exchange::Response;

use crate::command::CommandAck;
use crate::test_support::Fixture;
use crate::testing::{FakeHttpSender, response};
use crate::text::keys;
use crate::view::LoginView;

use super::*;

const DESCRIPTION: &str = r#"{"openapi": "3.0.4", "info": {"title": "Shop"},
    "servers": [{"url": "/api"}], "paths": {"/pet": {"get": {}}}}"#;
const URL: &str = "https://shop.example/openapi.json";

fn unauthorized(challenge: Option<&str>) -> Response {
    let mut answer = response(401, "text/plain", "who are you?");
    if let Some(challenge) = challenge {
        answer
            .headers
            .push(Header::new(header::WWW_AUTHENTICATE, challenge));
    }
    answer
}

fn alice() -> LoginView {
    LoginView {
        username: "alice".into(),
        password: "wonder:land".into(),
        remember: false,
    }
}

fn authorization(request: &ResolvedRequest) -> Option<&str> {
    request
        .headers
        .iter()
        .find(|header| header.name == header::AUTHORIZATION)
        .map(|header| header.value.as_str())
}

#[tokio::test]
async fn a_protected_description_asks_for_a_login_and_is_imported_with_it() {
    let fixture = Fixture::with_http(
        FakeHttpSender::new()
            .reply(Ok(unauthorized(Some("Basic realm=\"docs\""))))
            .reply(Ok(unauthorized(None)))
            .reply(Ok(response(200, "application/json", DESCRIPTION))),
    );
    let first = fixture.app.import_from_url(URL, None).await.unwrap_err();
    assert_eq!(first.user_text().key, keys::IMPORT_LOGIN);
    assert_eq!(first.user_text().args["host"], "shop.example");
    let rejected = fixture.app.import_from_url(URL, Some(&alice())).await;
    assert_eq!(
        rejected.unwrap_err().user_text().key,
        keys::IMPORT_LOGIN,
        "without a challenge header a login may still help"
    );
    let ack = fixture.app.import_from_url(URL, Some(&alice())).await;
    assert!(matches!(ack, Ok(CommandAck::CollectionImported { .. })));

    let sent = fixture.http.sent();
    assert_eq!(authorization(&sent[0]), None);
    // base64("alice:wonder:land")
    let expected = Some("Basic YWxpY2U6d29uZGVyOmxhbmQ=");
    assert_eq!(authorization(&sent[2]), expected);
}

#[tokio::test]
async fn other_kinds_of_login_are_reported_as_a_failed_download() {
    let fixture = Fixture::with_http(
        FakeHttpSender::new().reply(Ok(unauthorized(Some("Bearer realm=\"docs\"")))),
    );
    let error = fixture.app.import_from_url(URL, None).await.unwrap_err();
    assert_eq!(error.user_text().key, keys::IMPORT_DOWNLOAD);
    assert_eq!(error.user_text().args["detail"], "status 401");
}

#[tokio::test]
async fn a_login_in_the_address_does_not_end_up_in_the_collection() {
    let fixture = Fixture::with_http(
        FakeHttpSender::new()
            .reply(Ok(response(200, "application/json", DESCRIPTION)))
            .reply(Ok(response(200, "application/json", DESCRIPTION))),
    );
    let url = "https://bob:secret@shop.example/openapi.json";
    let CommandAck::CollectionImported { collection, .. } =
        fixture.app.import_from_url(url, None).await.unwrap()
    else {
        panic!("expected an import");
    };
    assert_eq!(collection.variables[0].value, "https://shop.example/api");
    fixture
        .app
        .import_from_url(url, Some(&alice()))
        .await
        .unwrap();
    let sent = fixture.http.sent();
    assert_eq!(sent[0].url.username(), "bob");
    assert_eq!(sent[1].url.as_str(), URL, "an entered login replaces it");
}

#[test]
fn the_password_is_not_shown_in_debug_output() {
    assert!(!format!("{:?}", alice()).contains("wonder"));
}
