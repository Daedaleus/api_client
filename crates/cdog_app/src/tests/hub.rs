use cdog_domain::transport::EffectiveTransport;

use super::*;
use crate::testing::response;

fn request(url: &str) -> ResolvedRequest {
    ResolvedRequest {
        method: HttpMethod::Get,
        url: Url::parse(url).unwrap(),
        headers: vec![Header::new("Cookie", "session=1")],
        body: None,
        verify_tls: true,
        transport: EffectiveTransport::default(),
        protos: None,
    }
}

fn answer(body: &str) -> Result<Negotiated, TransportError> {
    negotiated(&response(200, "application/json", body))
}

#[test]
fn the_addresses_of_a_hub() {
    assert!(is_hub(&request("signalrs://a.example/chat").url));
    assert!(!is_hub(&request("wss://a.example/chat").url));
    let hub = over_http(request("signalrs://a.example:8443/chat/?room=1")).unwrap();
    assert_eq!(hub.url.as_str(), "https://a.example:8443/chat/?room=1");
    let ask = negotiation(&hub);
    assert_eq!(
        ask.url.as_str(),
        "https://a.example:8443/chat/negotiate?room=1&negotiateVersion=1"
    );
    assert_eq!(ask.method, HttpMethod::Post);
    assert_eq!(ask.headers, hub.headers);
    let socket = socket(hub, "a+b").unwrap();
    assert_eq!(
        socket.url.as_str(),
        "wss://a.example:8443/chat/?room=1&id=a%2Bb"
    );
    let plain = over_http(request("signalr://localhost:5000/chat")).unwrap();
    assert_eq!(plain.url.as_str(), "http://localhost:5000/chat");
}

#[test]
fn a_hub_says_how_to_connect() {
    let transports = r#""availableTransports":[{"transport":"WebSockets"}]"#;
    let connect = |token: &str| Ok(Negotiated::Connect(token.into()));
    let both = format!(r#"{{"connectionToken":"t","connectionId":"i",{transports}}}"#);
    assert_eq!(answer(&both), connect("t"));
    let old = format!(r#"{{"connectionId":"i",{transports}}}"#);
    assert_eq!(answer(&old), connect("i"));
    assert_eq!(
        answer(r#"{"url":"https://azure.example/client/?hub=chat","accessToken":"secret"}"#),
        Ok(Negotiated::Elsewhere {
            url: Url::parse("https://azure.example/client/?hub=chat").unwrap(),
            token: "secret".into(),
        })
    );
    for refused in [
        r#"{"error":"no"}"#,
        r#"{"connectionId":"i","availableTransports":[{"transport":"LongPolling"}]}"#,
        &format!("{{{transports}}}"),
        r#"{"url":"nowhere"}"#,
        "<html>",
    ] {
        let error = answer(refused);
        assert!(matches!(error, Err(TransportError::Hub(_))), "{refused}");
    }
    assert_eq!(
        negotiated(&response(404, "text/plain", "")),
        Err(TransportError::NoSocket(404))
    );
}

#[test]
fn headers_of_the_user_do_not_go_to_another_server() {
    let url = Url::parse("https://azure.example/client/").unwrap();
    let other = elsewhere(request("https://a.example/chat"), url, "t");
    assert_eq!(
        other.headers,
        [Header::new(header::AUTHORIZATION, "Bearer t")]
    );
}

#[test]
fn a_call_gets_what_the_user_left_out() {
    assert_eq!(
        message(" {\"target\": \"Send\"} ", 3).unwrap(),
        r#"{"type":1,"arguments":[],"invocationId":"3","target": "Send"}"#
    );
    let whole = r#"{"type":4,"invocationId":"x","target":"Count","arguments":[1]}"#;
    assert_eq!(message(whole, 3).unwrap(), whole);
    let cancel = r#"{"type":5,"invocationId":"x"}"#;
    assert_eq!(message(cancel, 3).unwrap(), cancel);
    for wrong in [
        "",
        "hello",
        "[]",
        "{}",
        r#"{"target":1}"#,
        r#"{"target":"a","arguments":"b"}"#,
        r#"{"type":"1","target":"a"}"#,
    ] {
        assert_eq!(message(wrong, 1), None, "{wrong}");
    }
}

#[test]
fn records_are_put_together_and_taken_apart() {
    let mut records = Records::default();
    assert_eq!(records.add("{}\u{1e}{\"a\""), ["{}"]);
    assert_eq!(records.add(":1}"), Vec::<String>::new());
    assert_eq!(records.add("\u{1e}"), [r#"{"a":1}"#]);
    assert_eq!(ended("{}"), "{}\u{1e}");
}

#[test]
fn handshakes_and_pings_are_recognised() {
    assert_eq!(accepted("{}"), Ok(()));
    let error = r#"{"error":"The protocol 'json' is not supported."}"#;
    assert_eq!(
        accepted(error),
        Err(TransportError::Hub(
            "The protocol 'json' is not supported.".into()
        ))
    );
    assert!(accepted("nope").is_err());
    assert!(is_ping(PING.trim_end_matches(END)));
    assert!(!is_ping(r#"{"type":3}"#) && !is_ping("6"));
}
