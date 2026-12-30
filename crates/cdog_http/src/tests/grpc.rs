use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cdog_app::HttpSender;
use cdog_domain::protocol::HttpMethod;
use cdog_domain::transport::EffectiveTransport;
use h2::server;
use reqwest::header::{HeaderMap, HeaderValue};
use tokio::net::TcpListener;

use super::schema::{
    Files, Named, Question, ReflectionError, ReflectionRequest, ReflectionResponse, Services,
};
use super::*;
use crate::{DEFAULT_TIMEOUT, ReqwestSender};

const PROTO: &str = r#"
syntax = "proto3";
package shop;
import "common/item.proto";
import "google/protobuf/timestamp.proto";
service Orders {
  rpc Get(GetRequest) returns (common.Item);
  rpc List(GetRequest) returns (stream common.Item);
  rpc Add(stream common.Item) returns (GetRequest);
}
message GetRequest { string id = 1; google.protobuf.Timestamp at = 2; }
"#;
pub(super) const ITEM: &str = r#"
syntax = "proto3";
package common;
message Item { string name = 1; int32 count = 2; }
"#;

fn write_protos(dir: &Path) {
    std::fs::create_dir_all(dir.join("common")).unwrap();
    std::fs::write(dir.join("shop.proto"), PROTO).unwrap();
    std::fs::write(dir.join("common/item.proto"), ITEM).unwrap();
}

/// How the test server deals with reflection.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Reflection {
    Off,
    /// Only the older version, one file per question.
    Alpha,
}

/// What the test server got: path and headers.
type Seen = Arc<Mutex<Vec<(String, HeaderMap)>>>;

/// What a call is answered with.
struct Answer {
    messages: Vec<Vec<u8>>,
    status: &'static str,
    message: &'static str,
}

fn answer(path: &str, body: &[u8], reflection: Reflection) -> Answer {
    let ok = |messages| Answer {
        messages,
        status: "0",
        message: "",
    };
    // Item { name: "Tea", count: 2 }
    let item = b"\x0a\x03Tea\x10\x02".to_vec();
    match path {
        "/shop.Orders/Get" if body.ends_with(b"missing") => Answer {
            messages: Vec::new(),
            status: "5",
            message: "no%20order",
        },
        "/shop.Orders/Get" => ok(vec![item]),
        "/shop.Orders/List" => ok(vec![item.clone(), item]),
        // How many messages arrived, as the id.
        "/shop.Orders/Add" => {
            let count = body.windows(3).filter(|part| part == b"Tea").count();
            ok(vec![vec![0x0a, 1, b'0' + u8::try_from(count).unwrap()]])
        }
        "/grpc.reflection.v1alpha.ServerReflection/ServerReflectionInfo"
            if reflection == Reflection::Alpha =>
        {
            ok(vec![reflect(&body[5..])])
        }
        _ => Answer {
            messages: Vec::new(),
            status: "12",
            message: "",
        },
    }
}

fn reflect(request: &[u8]) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    write_protos(dir.path());
    let mut compiler = protox::Compiler::new([dir.path()]).unwrap();
    compiler
        .include_imports(true)
        .open_file("shop.proto")
        .unwrap();
    let name = match ReflectionRequest::decode(request).unwrap().question {
        Some(Question::Services(_)) => {
            let names = [
                "grpc.reflection.v1alpha.ServerReflection",
                "shop.Orders",
                // One it cannot describe.
                "shop.Hidden",
            ];
            let services = names.map(|name| Named { name: name.into() }).to_vec();
            return ReflectionResponse {
                services: Some(Services { services }),
                ..Default::default()
            }
            .encode_to_vec();
        }
        Some(Question::File(name)) => name,
        Some(Question::Symbol(symbol)) if symbol == "shop.Orders" => "shop.proto".into(),
        _ => String::new(),
    };
    let file = compiler
        .file_descriptor_set()
        .file
        .into_iter()
        .find(|file| file.name() == name && !name.starts_with("google/"));
    ReflectionResponse {
        error: file.is_none().then(|| ReflectionError {
            message: "not found".into(),
        }),
        services: None,
        files: file.map(|file| Files {
            files: vec![file.encode_to_vec()],
        }),
    }
    .encode_to_vec()
}

/// A gRPC server without TLS; returns its port and what it gets.
pub(super) async fn serve(reflection: Reflection) -> (u16, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Seen::default();
    let log = Arc::clone(&seen);
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let log = Arc::clone(&log);
            tokio::spawn(async move {
                let mut connection = server::handshake(stream).await.unwrap();
                while let Some(Ok((request, mut respond))) = connection.accept().await {
                    let log = Arc::clone(&log);
                    tokio::spawn(async move {
                        let (head, mut body) = request.into_parts();
                        let mut bytes = Vec::new();
                        while let Some(Ok(chunk)) = body.data().await {
                            bytes.extend(chunk);
                        }
                        let path = head.uri.path().to_owned();
                        let answer = answer(&path, &bytes, reflection);
                        log.lock().unwrap().push((path, head.headers));
                        let response = http::Response::builder()
                            .header("content-type", "application/grpc")
                            .header("x-server", "test")
                            .body(())
                            .unwrap();
                        let mut stream = respond.send_response(response, false).unwrap();
                        let framed = wire::frame(&answer.messages).unwrap();
                        stream.send_data(framed.into(), false).unwrap();
                        let mut trailers = HeaderMap::new();
                        trailers.insert("grpc-status", HeaderValue::from_static(answer.status));
                        trailers.insert("grpc-message", HeaderValue::from_static(answer.message));
                        stream.send_trailers(trailers).unwrap();
                    });
                }
            });
        }
    });
    (port, seen)
}

pub(super) fn request(
    port: u16,
    method: &str,
    body: &str,
    protos: Option<&Path>,
) -> ResolvedRequest {
    ResolvedRequest {
        method: HttpMethod::Get,
        url: Url::parse(&format!("grpc://127.0.0.1:{port}/shop.Orders/{method}")).unwrap(),
        headers: vec![
            Header::new("Authorization", "Bearer abc"),
            Header::new("Content-Type", "application/json"),
        ],
        body: Some(RequestBody::Bytes(body.into())),
        verify_tls: true,
        transport: EffectiveTransport::default(),
        protos: protos.map(Path::to_owned),
    }
}

async fn send(request: ResolvedRequest) -> Result<Response, TransportError> {
    ReqwestSender::new(DEFAULT_TIMEOUT)
        .unwrap()
        .send(request, None)
        .await
}

fn json(response: &Response) -> Value {
    serde_json::from_slice(&response.body).unwrap()
}

pub(super) fn protos() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write_protos(dir.path());
    dir
}

#[tokio::test]
async fn a_call_with_proto_files_takes_and_gives_json() {
    let (port, seen) = serve(Reflection::Off).await;
    let dir = protos();
    let body = r#"{"id": "7", "at": "2026-01-02T03:04:05Z"}"#;
    let response = send(request(port, "Get", body, Some(dir.path())))
        .await
        .unwrap();
    assert_eq!(response.status.as_u16(), 200);
    assert_eq!(
        json(&response),
        serde_json::json!({"name": "Tea", "count": 2})
    );
    assert_eq!(response.header("content-type"), Some("application/json"));
    assert_eq!(response.header("x-server"), Some("test"));
    assert_eq!(response.header("grpc-status"), Some("0"));

    let seen = seen.lock().unwrap();
    // The files were enough: the server was not asked for its schema.
    assert_eq!(seen.len(), 1);
    let (path, headers) = &seen[0];
    assert_eq!(path, "/shop.Orders/Get");
    assert_eq!(headers["authorization"], "Bearer abc");
    assert_eq!(headers["te"], "trailers");
    let types: Vec<_> = headers.get_all("content-type").iter().collect();
    assert_eq!(types, ["application/grpc"]);
}

#[tokio::test]
async fn without_files_the_server_is_asked_for_the_schema() {
    let (port, seen) = serve(Reflection::Alpha).await;
    let empty = tempfile::tempdir().unwrap();
    let response = send(request(port, "Get", "", Some(empty.path())))
        .await
        .unwrap();
    assert_eq!(json(&response)["name"], "Tea");
    let paths: Vec<_> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|(p, _)| p.clone())
        .collect();
    assert_eq!(
        paths.first().unwrap(),
        "/grpc.reflection.v1.ServerReflection/ServerReflectionInfo"
    );
    assert_eq!(paths.last().unwrap(), "/shop.Orders/Get");
}

#[tokio::test]
async fn streams_are_lists() {
    let (port, _) = serve(Reflection::Off).await;
    let dir = protos();
    let listed = send(request(port, "List", "{}", Some(dir.path())))
        .await
        .unwrap();
    assert_eq!(json(&listed).as_array().unwrap().len(), 2);
    let items = r#"[{"name": "Tea"}, {"name": "Tea", "count": 3}]"#;
    let added = send(request(port, "Add", items, Some(dir.path())))
        .await
        .unwrap();
    assert_eq!(json(&added)["id"], "2");
}

#[tokio::test]
async fn a_failed_call_has_the_matching_http_status() {
    let (port, _) = serve(Reflection::Off).await;
    let dir = protos();
    let response = send(request(
        port,
        "Get",
        r#"{"id": "missing"}"#,
        Some(dir.path()),
    ))
    .await
    .unwrap();
    assert_eq!(response.status.as_u16(), 404);
    let expected = serde_json::json!({"code": 5, "status": "NOT_FOUND", "message": "no order"});
    assert_eq!(json(&response), expected);
}

#[tokio::test]
async fn what_does_not_fit_the_schema_is_explained() {
    let (port, seen) = serve(Reflection::Off).await;
    let dir = protos();
    for body in ["{", r#"{"unknown": 1}"#, r#"[{"id": "1"}]"#] {
        let error = send(request(port, "Get", body, Some(dir.path())))
            .await
            .unwrap_err();
        assert!(matches!(error, TransportError::GrpcMessage(_)), "{error}");
    }
    let mut multipart = request(port, "Get", "", Some(dir.path()));
    multipart.body = Some(RequestBody::Multipart(Vec::new()));
    let error = send(multipart).await.unwrap_err();
    assert!(matches!(error, TransportError::GrpcMessage(_)), "{error}");

    let schema_error = |result: Result<Response, TransportError>| match result {
        Err(TransportError::GrpcSchema(detail)) => detail,
        other => panic!("{other:?}"),
    };
    let unknown = send(request(port, "Nope", "", Some(dir.path()))).await;
    assert_eq!(schema_error(unknown), "shop.Orders has no method Nope.");
    assert!(seen.lock().unwrap().is_empty());
    // Neither files nor reflection.
    assert_eq!(schema_error(send(request(port, "Get", "", None)).await), "");
    std::fs::write(dir.path().join("bad.proto"), "nonsense").unwrap();
    let bad = schema_error(send(request(port, "Get", "", Some(dir.path()))).await);
    assert!(bad.contains("bad.proto"), "{bad}");
}

#[tokio::test]
async fn reflection_says_when_it_does_not_know_the_service() {
    let (port, _) = serve(Reflection::Alpha).await;
    let mut other = request(port, "Get", "", None);
    other.url.set_path("/other.Service/Get");
    let error = send(other).await.unwrap_err();
    assert_eq!(error, TransportError::GrpcSchema("not found".into()));
}

#[tokio::test]
async fn a_silent_server_times_out() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut slow = request(listener.local_addr().unwrap().port(), "Get", "", None);
    slow.transport.timeout = Duration::from_millis(200);
    assert_eq!(send(slow).await.unwrap_err(), TransportError::Timeout);
}

#[test]
fn the_url_names_service_and_method() {
    let of = |url: &str| Target::of(&Url::parse(url).unwrap());
    let target = of("grpcs://example.com/shop.Orders/Get?x=1").unwrap();
    assert_eq!(target.origin.as_str(), "https://example.com/");
    assert_eq!(
        (target.service.as_str(), target.method.as_str()),
        ("shop.Orders", "Get")
    );
    for url in [
        "grpc://localhost:1",
        "grpc://localhost/shop.Orders",
        "grpc://localhost/a/b/c",
    ] {
        assert!(
            matches!(of(url), Err(TransportError::GrpcSchema(_))),
            "{url}"
        );
    }
}

#[test]
fn unknown_codes_count_as_unknown() {
    assert_eq!((status::name(5), status::to_http(5)), ("NOT_FOUND", 404));
    assert_eq!((status::name(99), status::to_http(99)), ("UNKNOWN", 500));
}

#[test]
fn damaged_messages_are_refused() {
    for bytes in [&[0, 0][..], &[0, 0, 0, 0, 9, 1], &[1, 0, 0, 0, 0]] {
        assert!(wire::unframe(bytes).is_err());
    }
}

/// An HTTP/1.1 server – or a proxy, which cannot pass on HTTP/2 without TLS.
#[tokio::test]
async fn an_answer_that_is_no_grpc_is_explained() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let answer = b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n";
        tokio::io::AsyncWriteExt::write_all(&mut stream, answer)
            .await
            .unwrap();
        // Read on, so the answer is not lost in a reset.
        let mut rest = Vec::new();
        let _ = tokio::io::AsyncReadExt::read_to_end(&mut stream, &mut rest).await;
    });
    let error = send(request(port, "Get", "", None)).await.unwrap_err();
    assert!(matches!(error, TransportError::GrpcProtocol(_)), "{error}");
}

#[tokio::test]
async fn a_server_that_is_not_there_is_a_connection_error() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let error = send(request(port, "Get", "", None)).await.unwrap_err();
    assert!(matches!(error, TransportError::Connect(_)), "{error}");
}
