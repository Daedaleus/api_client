use std::sync::Arc;
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::broadcast;
use tokio::time::timeout;

use super::*;
use crate::app::Ports;
use crate::command::Command;
use crate::ports::{DefaultSettings, NoAssist, NoCookieStore, NoHistory};
use crate::testing::{FakeBrowserLogin, FakeHttpSender, FakeScriptRunner, FakeVault, MemoryStore};
use crate::text::keys;
use crate::view::VariableDraft;
use crate::view::{AuthDraft, BodyDraft};

type TestApp = App<
    Arc<FakeHttpSender>,
    MemoryStore,
    FakeVault,
    FakeBrowserLogin,
    FakeScriptRunner,
    NoAssist,
    NoHistory,
    DefaultSettings,
>;

fn app() -> (TestApp, Arc<FakeHttpSender>) {
    let fake = Arc::new(FakeHttpSender::new());
    let app = App::new(
        Ports {
            http: Arc::clone(&fake),
            store: MemoryStore::new(),
            vault: FakeVault::default(),
            login: FakeBrowserLogin::new(),
            scripts: FakeScriptRunner::new(),
            assist: NoAssist,
            history: NoHistory,
            settings: DefaultSettings,
            cookies: Box::new(NoCookieStore),
        },
        Handle::current(),
    );
    (app, fake)
}

fn request(url: &str, text: &str) -> Box<OutgoingRequest> {
    let mut request = OutgoingRequest::get(url);
    request.body = BodyDraft::Text {
        content: text.into(),
    };
    request.variables = vec![VariableDraft {
        name: "who".into(),
        value: "Ada".into(),
        enabled: true,
        secret: false,
    }];
    Box::new(request)
}

fn open(app: &TestApp, url: &str) -> SocketId {
    let ack = app
        .execute(Command::OpenSocket {
            request: request(url, ""),
        })
        .unwrap();
    let CommandAck::SocketOpening { socket_id } = ack else {
        panic!("expected an opening socket, got {ack:?}");
    };
    socket_id
}

fn send(app: &TestApp, socket_id: SocketId, text: &str) -> Result<CommandAck, AppError> {
    app.execute(Command::SendSocketMessage {
        socket_id,
        request: request("ws://x", text),
    })
}

async fn next(events: &mut broadcast::Receiver<AppEvent>) -> AppEvent {
    timeout(Duration::from_secs(5), events.recv())
        .await
        .expect("an event in time")
        .unwrap()
}

#[tokio::test]
async fn messages_go_out_with_variables_and_come_back() {
    let (app, fake) = app();
    let mut events = app.subscribe();
    let socket_id = open(&app, "wss://example.com/chat");
    assert_eq!(
        next(&mut events).await,
        AppEvent::SocketOpened { socket_id }
    );
    let sent = &fake.sent()[0];
    assert_eq!(sent.url.as_str(), "wss://example.com/chat");
    assert_eq!(sent.body, None);

    let ack = send(&app, socket_id, "hello {{who}}").unwrap();
    let message = SocketMessageView::text("hello Ada", true);
    assert_eq!(ack, CommandAck::SocketMessageSent { message });
    assert_eq!(
        next(&mut events).await,
        AppEvent::SocketMessage {
            socket_id,
            message: SocketMessageView::text("hello Ada", false),
        }
    );
    send(&app, socket_id, "bytes").unwrap();
    assert_eq!(
        next(&mut events).await,
        AppEvent::SocketMessage {
            socket_id,
            message: SocketMessageView::binary(&[0, 1, 2]),
        }
    );

    let ack = app.execute(Command::CloseSocket { socket_id }).unwrap();
    assert_eq!(ack, CommandAck::SocketClosing);
    assert_eq!(
        next(&mut events).await,
        AppEvent::SocketClosed {
            socket_id,
            code: Some(1000),
            reason: "bye".into(),
            error: None,
        }
    );
    let error = send(&app, socket_id, "late").unwrap_err();
    assert_eq!(error.user_text().key, keys::SOCKET_NOT_OPEN);
}

#[tokio::test]
async fn refused_and_broken_connections_say_why() {
    let (app, _) = app();
    let mut events = app.subscribe();
    open(&app, "ws://refused.example.com");
    let AppEvent::SocketClosed { error, .. } = next(&mut events).await else {
        panic!("expected a closed socket");
    };
    let error = error.unwrap();
    assert_eq!(error.key, keys::SOCKET_REFUSED);
    assert_eq!(error.args["status"], "403");

    let socket_id = open(&app, "ws://example.com");
    next(&mut events).await;
    send(&app, socket_id, "break").unwrap();
    let AppEvent::SocketClosed { error, .. } = next(&mut events).await else {
        panic!("expected a closed socket");
    };
    assert_eq!(error.unwrap().key, keys::REQUEST);
}

#[tokio::test]
async fn what_cannot_work_is_refused_at_once() {
    let (app, _) = app();
    let key = |command| app.execute(command).unwrap_err().user_text().key;
    assert_eq!(
        key(Command::OpenSocket {
            request: request("http://example.com", ""),
        }),
        keys::URL_SCHEME
    );
    assert_eq!(
        key(Command::SendRequest {
            request: *request("ws://example.com", ""),
        }),
        keys::URL_SCHEME
    );
    let mut digest = request("ws://example.com", "");
    digest.auth = AuthDraft::Digest {
        username: "ada".into(),
        password: "pw".into(),
    };
    assert_eq!(
        key(Command::OpenSocket { request: digest }),
        keys::SOCKET_DIGEST
    );
    let socket_id = open(&app, "ws://example.com");
    let mut empty = request("ws://example.com", "");
    empty.body = BodyDraft::None;
    assert_eq!(
        key(Command::SendSocketMessage {
            socket_id,
            request: empty,
        }),
        keys::SOCKET_MESSAGE_KIND
    );
}
