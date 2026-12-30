use std::sync::{Arc, Mutex};

use cdog_app::HttpSender;
use cdog_domain::cookie::CookieJar;
use cdog_domain::exchange::Header;
use cdog_domain::protocol::HttpMethod;
use cdog_domain::transport::EffectiveTransport;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use url::Url;

use super::*;
use crate::{DEFAULT_TIMEOUT, ReqwestSender};

fn request(port: u16) -> ResolvedRequest {
    ResolvedRequest {
        protos: None,
        method: HttpMethod::Get,
        url: Url::parse(&format!("ws://127.0.0.1:{port}/chat")).unwrap(),
        headers: vec![Header::new("Authorization", "Bearer abc")],
        body: None,
        verify_tls: true,
        transport: EffectiveTransport::default(),
    }
}

async fn listener() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

/// Reads the request's head and answers with `answer(key)`.
async fn handshake(stream: &mut TcpStream, answer: impl Fn(&str) -> String) -> String {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(stream.read_u8().await.unwrap());
    }
    let head = String::from_utf8(head).unwrap();
    let key = head
        .lines()
        .find_map(|line| line.strip_prefix("sec-websocket-key: "))
        .unwrap_or_default();
    stream.write_all(answer(key).as_bytes()).await.unwrap();
    head
}

fn accept(key: &str) -> String {
    format!(
        "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\
         Set-Cookie: seen=1\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        derive_accept_key(key.as_bytes())
    )
}

/// Accepts one connection and returns the request's head with the socket.
async fn accepted(listener: TcpListener) -> (String, WebSocketStream<TcpStream>) {
    let (mut stream, _) = listener.accept().await.unwrap();
    let head = handshake(&mut stream, accept).await;
    let socket = WebSocketStream::from_raw_socket(stream, Role::Server, None).await;
    (head, socket)
}

fn sender() -> ReqwestSender {
    ReqwestSender::new(DEFAULT_TIMEOUT).unwrap()
}

#[tokio::test]
async fn messages_go_both_ways_until_the_user_closes() {
    let (listener, port) = listener().await;
    let server = tokio::spawn(async move {
        let (head, mut socket) = accepted(listener).await;
        while let Some(Ok(message)) = socket.next().await {
            if message.is_text() {
                socket.send(Message::Ping(Vec::new().into())).await.unwrap();
                socket.send(message).await.unwrap();
                socket.send(Message::binary(vec![1, 2])).await.unwrap();
            }
        }
        head
    });
    let jar = Arc::new(Mutex::new(CookieJar::default()));
    let (messages, outgoing) = mpsc::unbounded_channel();
    let mut incoming = sender()
        .connect(request(port), Some(Arc::clone(&jar)), outgoing)
        .await
        .unwrap();
    messages.send("grün".to_owned()).unwrap();
    assert_eq!(
        incoming.recv().await,
        Some(SocketEvent::Text("grün".into()))
    );
    assert_eq!(incoming.recv().await, Some(SocketEvent::Binary(vec![1, 2])));
    drop(messages);
    assert!(matches!(
        incoming.recv().await,
        Some(SocketEvent::Closed { .. })
    ));
    assert_eq!(incoming.recv().await, None);

    let head = server.await.unwrap();
    assert!(head.starts_with("GET /chat HTTP/1.1"));
    assert!(head.contains("authorization: Bearer abc"));
    assert!(head.contains("sec-websocket-version: 13"));
    assert_eq!(jar.lock().unwrap().cookies(0).count(), 1);
}

#[tokio::test]
async fn the_server_closes_with_code_and_reason() {
    let (listener, port) = listener().await;
    tokio::spawn(async move {
        let (_, mut socket) = accepted(listener).await;
        let frame = CloseFrame {
            code: CloseCode::Away,
            reason: "restart".into(),
        };
        socket.close(Some(frame)).await.unwrap();
        while socket.next().await.is_some() {}
    });
    let (_messages, outgoing) = mpsc::unbounded_channel();
    let mut incoming = sender()
        .connect(request(port), None, outgoing)
        .await
        .unwrap();
    assert_eq!(
        incoming.recv().await,
        Some(SocketEvent::Closed {
            code: Some(1001),
            reason: "restart".into(),
        })
    );
}

#[tokio::test]
async fn a_broken_connection_is_reported() {
    let (listener, port) = listener().await;
    tokio::spawn(async move { drop(accepted(listener).await) });
    let (_messages, outgoing) = mpsc::unbounded_channel();
    let mut incoming = sender()
        .connect(request(port), None, outgoing)
        .await
        .unwrap();
    assert!(matches!(
        incoming.recv().await,
        Some(SocketEvent::Failed(_))
    ));
}

#[tokio::test]
async fn other_answers_are_no_connection() {
    for (answer, expected) in [
        (
            "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n",
            TransportError::NoSocket(401),
        ),
        (
            "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\r\n",
            TransportError::Other("the server's answer is no WebSocket handshake".into()),
        ),
    ] {
        let (listener, port) = listener().await;
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            handshake(&mut stream, |_| answer.to_owned()).await;
        });
        let (_messages, outgoing) = mpsc::unbounded_channel();
        let error = sender()
            .connect(request(port), None, outgoing)
            .await
            .unwrap_err();
        assert_eq!(error, expected);
    }
}

#[tokio::test]
async fn a_silent_server_times_out() {
    let (_listener, port) = listener().await;
    let mut slow = request(port);
    slow.transport.timeout = Duration::from_millis(200);
    let (_messages, outgoing) = mpsc::unbounded_channel();
    let error = sender().connect(slow, None, outgoing).await.unwrap_err();
    assert_eq!(error, TransportError::Timeout);
}
