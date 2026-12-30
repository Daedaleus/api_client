use std::time::Duration;

use cdog_domain::exchange::Header;

use super::*;
use crate::app::Ports;
use crate::command::{Command, CommandAck, Query, QueryResult};
use crate::ports::{NoAssist, NoHistory, SecretError};
use crate::test_support::Fixture;
use crate::testing::{FakeHttpSender, FakeVault, MemoryCookies, response};
use crate::text::keys;
use crate::view::{OutgoingRequest, SendContext};

/// A sender that answers `count` requests, setting `session=s3cret` each time.
fn login_server(count: usize) -> FakeHttpSender {
    (0..count).fold(FakeHttpSender::new(), |http, _| {
        let mut login = response(200, "text/plain", "");
        login.headers.push(Header::new(
            "Set-Cookie",
            "session=s3cret; Path=/; HttpOnly",
        ));
        http.reply(Ok(login))
    })
}

fn request(collection: Option<&str>) -> OutgoingRequest {
    let mut request = OutgoingRequest::get("https://x.example/login");
    request.context = collection.map(|id| SendContext {
        session: None,
        collection_id: id.to_owned(),
        request_id: None,
        environment_id: None,
    });
    request
}

/// Sends and waits; the cookie problems reported meanwhile.
async fn send(fixture: &Fixture, collection: Option<&str>) -> Vec<String> {
    let mut events = fixture.app.subscribe();
    fixture.run(Command::SendRequest {
        request: request(collection),
    });
    let mut problems = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), events.recv())
            .await
            .expect("run finishes")
            .expect("channel open");
        match event {
            AppEvent::CookiesNotKept { error } => problems.push(error.key.to_string()),
            AppEvent::RunFinished { .. } => return problems,
            _ => {}
        }
    }
}

fn names(app: &crate::test_support::TestApp, collection: Option<&str>) -> Vec<String> {
    let answer = app
        .query(Query::Cookies {
            collection_id: collection.map(Into::into),
        })
        .unwrap();
    let QueryResult::Cookies { cookies } = answer else {
        panic!("expected cookies, got {answer:?}");
    };
    cookies.into_iter().map(|cookie| cookie.name).collect()
}

/// The app after a restart: the same files, nothing in memory.
fn restarted(fixture: &Fixture) -> crate::test_support::TestApp {
    let app = App::new(
        Ports {
            http: Arc::clone(&fixture.http),
            store: Arc::clone(&fixture.store),
            vault: Arc::clone(&fixture.vault),
            login: Arc::clone(&fixture.browser),
            scripts: Arc::clone(&fixture.scripts),
            assist: Arc::clone(&fixture.assist),
            history: Arc::clone(&fixture.history),
            settings: Arc::clone(&fixture.settings),
            cookies: Box::new(Arc::clone(&fixture.cookies)),
        },
        tokio::runtime::Handle::current(),
    );
    app.execute(Command::OpenCollection {
        path: "shop".into(),
    })
    .unwrap();
    app
}

fn sealed(text: &str) -> Vec<u8> {
    FakeVault::seal(
        &SecretValues::from([(COOKIES.to_owned(), text.to_owned())]),
        &[FakeVault::OWN_KEY],
    )
}

#[tokio::test]
async fn cookies_survive_a_restart_per_collection_and_outside() {
    let fixture = Fixture::with_http(login_server(2));
    let collection = Some(fixture.collection.as_str());
    assert_eq!(send(&fixture, collection).await, [""; 0]);
    assert!(fixture.cookies.kept(&fixture.collection).is_some());
    assert_eq!(fixture.cookies.kept(NO_COLLECTION), None);
    assert_eq!(send(&fixture, None).await, [""; 0]);
    assert!(fixture.cookies.kept(NO_COLLECTION).is_some());

    let app = restarted(&fixture);
    assert_eq!(names(&app, collection), ["session"]);
    assert_eq!(names(&app, None), ["session"]);

    // Deleting them all removes the file, too.
    app.execute(Command::ClearCookies {
        collection_id: collection.map(Into::into),
    })
    .unwrap();
    assert_eq!(fixture.cookies.kept(&fixture.collection), None);
}

#[tokio::test]
async fn a_jar_is_written_only_when_it_changed() {
    let fixture = Fixture::with_http(login_server(2));
    let collection = Some(fixture.collection.as_str());
    send(&fixture, collection).await;
    send(&fixture, collection).await;
    assert_eq!(names(&fixture.app, collection), ["session"]);
    assert_eq!(fixture.cookies.saves(), 1);
}

#[tokio::test]
async fn closing_a_collection_keeps_its_cookies_for_the_next_time() {
    let fixture = Fixture::with_http(login_server(1));
    let collection = Some(fixture.collection.as_str());
    send(&fixture, collection).await;
    fixture.run(Command::CloseCollection {
        collection_id: fixture.collection.clone(),
    });
    fixture.run(Command::OpenCollection {
        path: "shop".into(),
    });
    assert_eq!(names(&fixture.app, collection), ["session"]);
}

#[tokio::test]
async fn expired_cookies_are_not_read_back() {
    let fixture = Fixture::new();
    let cookie = |name: &str, expires: &str| {
        format!(
            r#"{{"name":"{name}","value":"1","domain":"x.example","host_only":true,"path":"/","expires":{expires},"secure":false,"http_only":false}}"#
        )
    };
    let stored = format!(
        r#"{{"version":1,"cookies":[{},{}]}}"#,
        cookie("old", "1000"),
        cookie("new", "null")
    );
    fixture.cookies.put(NO_COLLECTION, &sealed(&stored));
    assert_eq!(names(&fixture.app, None), ["new"]);
}

#[tokio::test]
async fn unusable_jars_are_reported_and_set_aside() {
    for data in [
        b"garbage".to_vec(),
        sealed("not json"),
        sealed(r#"{"version":99,"cookies":[]}"#),
        FakeVault::seal(&SecretValues::new(), &[FakeVault::OWN_KEY]),
        FakeVault::seal(&SecretValues::new(), &["age1someone-else"]),
    ] {
        let fixture = Fixture::with_http(login_server(1));
        fixture.cookies.put(NO_COLLECTION, &data);
        assert_eq!(send(&fixture, None).await.len(), 1);
        assert_eq!(fixture.cookies.aside(), [data]);
        // The new cookies are kept from now on.
        assert_eq!(names(&restarted(&fixture), None), ["session"]);
    }
}

#[tokio::test]
async fn failing_to_keep_cookies_is_reported_and_they_still_work() {
    let fixture = Fixture::with_http(login_server(2));
    assert_eq!(names(&fixture.app, None), [""; 0]);
    fixture.cookies.failing("disk full");
    assert_eq!(send(&fixture, None).await, [keys::COOKIES]);
    assert_eq!(names(&fixture.app, None), ["session"]);

    // Reading and setting aside fail as well: both are reported.
    let collection = Some(fixture.collection.as_str());
    let problems = send(&fixture, collection).await;
    assert_eq!(problems, [keys::COOKIES; 3]);
}

#[tokio::test]
async fn without_a_key_nothing_is_written_in_plain_text() {
    let fixture = Fixture::with_http(login_server(1));
    assert_eq!(names(&fixture.app, None), [""; 0]);
    fixture.vault.fail_next(SecretError::Key("locked".into()));
    assert_eq!(send(&fixture, None).await, [keys::SECRET_KEY]);
    assert_eq!(fixture.cookies.kept(NO_COLLECTION), None);
}

#[tokio::test]
async fn unsaved_imports_keep_their_cookies_in_memory_only() {
    let fixture = Fixture::with_http(login_server(1));
    let id = fixture.collection.parse().unwrap();
    fixture.app.temporary().insert(id);
    let collection = Some(fixture.collection.as_str());
    send(&fixture, collection).await;
    assert_eq!(names(&fixture.app, collection), ["session"]);
    assert_eq!(fixture.cookies.saves(), 0);
}

#[tokio::test]
async fn an_app_may_keep_no_cookies_at_all() {
    let app = App::new(
        Ports {
            http: FakeHttpSender::new(),
            store: crate::testing::MemoryStore::new(),
            vault: FakeVault::default(),
            login: crate::testing::FakeBrowserLogin::new(),
            scripts: crate::testing::FakeScriptRunner::new(),
            assist: NoAssist,
            history: NoHistory,
            settings: crate::ports::DefaultSettings,
            cookies: Box::new(crate::ports::NoCookieStore),
        },
        tokio::runtime::Handle::current(),
    );
    let cookie = crate::view::CookieView {
        name: "a".into(),
        value: "1".into(),
        domain: "x.example".into(),
        host_only: true,
        path: "/".into(),
        expires: None,
        secure: false,
        http_only: false,
    };
    let ack = app
        .execute(Command::SaveCookie {
            collection_id: None,
            original: None,
            cookie: cookie.clone(),
        })
        .unwrap();
    assert_eq!(
        ack,
        CommandAck::CookiesChanged {
            cookies: vec![cookie]
        }
    );
    let ack = app
        .execute(Command::ClearCookies {
            collection_id: None,
        })
        .unwrap();
    assert_eq!(ack, CommandAck::CookiesChanged { cookies: vec![] });
    let store: Box<dyn crate::ports::CookieStore> = Box::new(crate::ports::NoCookieStore);
    assert_eq!(store.set_aside("x"), Ok(()));
    let shared = Arc::new(MemoryCookies::new());
    assert_eq!(crate::ports::CookieStore::load(&shared, "x"), Ok(None));
}
