use cdog_domain::exchange::{Header, Response};

use crate::ports::TransportError;
use crate::test_support::Fixture;
use crate::testing::{FakeHttpSender, response};

use super::*;

fn page() -> Url {
    crate::about::latest_release()
}

fn redirect(to: &str) -> Response {
    let mut answer = response(302, "text/html", "");
    answer.headers.push(Header::new(header::LOCATION, to));
    answer
}

async fn check(reply: Result<Response, TransportError>) -> Result<Option<String>, AppError> {
    let fixture = Fixture::with_http(FakeHttpSender::new().reply(reply));
    fixture.app.check_version(page()).await
}

#[tokio::test]
async fn the_newest_release_is_read_from_the_redirect() {
    let http =
        FakeHttpSender::new().reply(Ok(redirect("https://example.com/releases/tag/v999.0.0")));
    let fixture = Fixture::with_http(http);
    let newest = fixture.app.check_version(page()).await.unwrap();
    assert_eq!(newest.as_deref(), Some("999.0.0"));

    // One plain request that says nothing about the user.
    let sent = fixture.http.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].method, HttpMethod::Head);
    assert_eq!(sent[0].url, page());
    assert_eq!(sent[0].headers, vec![]);
    assert!(!sent[0].transport.follow_redirects);
    assert!(!sent[0].transport.cookies);

    let same = format!("https://example.com/releases/tag/v{VERSION}");
    assert_eq!(check(Ok(redirect(&same))).await.unwrap(), None);
}

#[tokio::test]
async fn anything_but_a_redirect_is_an_error() {
    let answer = check(Ok(response(200, "text/html", "sign in to the Wi-Fi"))).await;
    assert_eq!(answer.unwrap_err(), AppError::Download("status 200".into()));
    let offline = check(Err(TransportError::Timeout)).await;
    assert!(matches!(offline, Err(AppError::Download(_))));
}
