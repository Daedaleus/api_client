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
    app_with(FakeHttpSender::new())
}

fn app_with(http: FakeHttpSender) -> (TestApp, Arc<FakeHttpSender>) {
    let fake = Arc::new(http);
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

const NEGOTIATED: &str =
    r#"{"connectionToken":"t0k","availableTransports":[{"transport":"WebSockets"}]}"#;

fn answers(bodies: &[&str]) -> FakeHttpSender {
    bodies.iter().fold(FakeHttpSender::new(), |fake, body| {
        fake.reply(Ok(crate::testing::response(200, "application/json", body)))
    })
}

/// The error a connection to `url` ends with before it is open.
async fn refusal(http: FakeHttpSender, url: &str) -> UserText {
    let (app, _) = app_with(http);
    let mut events = app.subscribe();
    open(&app, url);
    match next(&mut events).await {
        AppEvent::SocketClosed {
            error: Some(error), ..
        } => error,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn a_hub_is_asked_first_then_called_and_kept_open() {
    let (app, fake) = app_with(answers(&[NEGOTIATED]));
    let mut events = app.subscribe();
    // The fake hub sends everything back, which also accepts the handshake.
    let socket_id = open(&app, "signalrs://example.com/chat");
    assert_eq!(
        next(&mut events).await,
        AppEvent::SocketOpened { socket_id }
    );
    let sent: Vec<String> = fake.sent().iter().map(|it| it.url.to_string()).collect();
    assert_eq!(
        sent,
        [
            "https://example.com/chat/negotiate?negotiateVersion=1",
            "wss://example.com/chat?id=t0k"
        ]
    );

    let call = r#"{"target":"Greet","arguments":["{{who}}"]}"#;
    let record = r#"{"type":1,"invocationId":"1","target":"Greet","arguments":["Ada"]}"#;
    let ack = send(&app, socket_id, call).unwrap();
    let message = SocketMessageView::text(record, true);
    assert_eq!(ack, CommandAck::SocketMessageSent { message });
    assert_eq!(
        next(&mut events).await,
        AppEvent::SocketMessage {
            socket_id,
            message: SocketMessageView::text(record, false),
        }
    );
    let error = send(&app, socket_id, "hello").unwrap_err();
    assert_eq!(error.user_text().key, keys::HUB_MESSAGE);

    tokio::time::sleep(PING_INTERVAL * 2 + Duration::from_secs(1)).await;
    let messages = fake.messages();
    assert_eq!(messages[0], hub::HANDSHAKE);
    assert_eq!(messages[1], format!("{record}\u{1e}"));
    assert_eq!(messages[2..], [hub::PING, hub::PING]);

    app.execute(Command::CloseSocket { socket_id }).unwrap();
    // The answers to the pings are not reported.
    assert!(matches!(
        next(&mut events).await,
        AppEvent::SocketClosed {
            code: Some(1000),
            ..
        }
    ));
}

#[tokio::test]
async fn a_hub_can_refer_to_another_server() {
    let referral = r#"{"url":"https://azure.example/client/?hub=chat","accessToken":"azure"}"#;
    let (app, fake) = app_with(answers(&[referral, NEGOTIATED]));
    let mut events = app.subscribe();
    let mut request = request("signalr://localhost:5000/chat", "");
    request.auth = AuthDraft::Bearer {
        token: "mine".into(),
    };
    app.execute(Command::OpenSocket { request }).unwrap();
    assert!(matches!(
        next(&mut events).await,
        AppEvent::SocketOpened { .. }
    ));
    let sent = fake.sent();
    let token = |index: usize| sent[index].headers[0].value.as_str();
    assert_eq!(token(0), "Bearer mine");
    assert_eq!(sent[1].url.host_str(), Some("azure.example"));
    assert_eq!(token(1), "Bearer azure");
    assert_eq!(
        sent[2].url.as_str(),
        "wss://azure.example/client/?hub=chat&id=t0k"
    );

    let error = refusal(answers(&[referral; 5]), "signalr://example.com").await;
    assert_eq!(error.key, keys::HUB_REFUSED);
}

#[tokio::test]
async fn a_hub_that_refuses_says_why() {
    let error = refusal(answers(&["<html>"]), "signalr://example.com").await;
    assert_eq!(error.key, keys::HUB_REFUSED);
    let error = refusal(answers(&[NEGOTIATED]), "signalr://refused.example.com").await;
    assert_eq!(error.key, keys::SOCKET_REFUSED);
}

#[tokio::test]
async fn the_first_message_has_to_be_the_answer_to_the_handshake() {
    async fn first(events: Vec<SocketEvent>) -> Result<Vec<String>, TransportError> {
        let (sender, mut incoming) = mpsc::channel(8);
        for event in events {
            sender.send(event).await.unwrap();
        }
        drop(sender);
        let (outgoing, _messages) = mpsc::unbounded_channel();
        let mut link = HubLink {
            sender: outgoing.downgrade(),
            records: Records::default(),
            early: Vec::new(),
        };
        link.first_records(&mut incoming).await
    }
    let text = |text: &str| SocketEvent::Text(text.into());
    let records = first(vec![text("{"), text("}\u{1e}{\"type\":6}\u{1e}")]).await;
    assert_eq!(records.unwrap(), ["{}", r#"{"type":6}"#]);
    let closed = |reason: &str| SocketEvent::Closed {
        code: None,
        reason: reason.into(),
    };
    assert_eq!(
        first(vec![closed("busy")]).await,
        Err(TransportError::Hub("busy".into()))
    );
    let reset = TransportError::Other("reset".into());
    assert_eq!(
        first(vec![SocketEvent::Failed(reset.clone())]).await,
        Err(reset)
    );
    for silent in [vec![], vec![closed("")], vec![SocketEvent::Binary(vec![1])]] {
        assert!(matches!(first(silent).await, Err(TransportError::Hub(_))));
    }
}
