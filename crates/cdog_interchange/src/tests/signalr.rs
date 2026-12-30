//! Messages from the examples of the protocol's specification; Blazor's
//! render batches are built the way its `RenderBatchWriter` does.

use serde_json::json;

use super::*;

fn one(text: &str) -> HubMessage {
    let mut decoded = decode(text).unwrap();
    assert_eq!((decoded.messages.len(), decoded.unread_bytes), (1, 0));
    decoded.messages.remove(0)
}

/// The value as a message in hex, after its length.
fn message(value: &rmpv::Value) -> String {
    let mut body = Vec::new();
    rmpv::encode::write_value(&mut body, value).unwrap();
    let mut bytes = Vec::new();
    push_length(&mut bytes, body.len());
    bytes.extend(body);
    hex(&bytes)
}

fn hex(bytes: &[u8]) -> String {
    let digits = bytes.iter().map(|byte| format!("{byte:02x}"));
    digits.collect::<Vec<_>>().join(" ")
}

fn push_length(bytes: &mut Vec<u8>, mut length: usize) {
    while length >= 0x80 {
        bytes.push(u8::try_from(length & 0x7f).unwrap() | 0x80);
        length >>= 7;
    }
    bytes.push(u8::try_from(length).unwrap());
}

fn call(target: &str, arguments: Vec<rmpv::Value>) -> HubMessage {
    one(&message(&rmpv::Value::Array(vec![
        1.into(),
        rmpv::Value::Map(vec![]),
        rmpv::Value::Nil,
        target.into(),
        rmpv::Value::Array(arguments),
        rmpv::Value::Array(vec![]),
    ])))
}

#[test]
fn a_call_reads_the_same_in_every_notation() {
    let expected = HubMessage {
        kind: MessageKind::Invocation,
        target: Some("method".into()),
        about: None,
        content: json!({
            "type": 1, "invocationId": "xyz", "target": "method", "arguments": [42]
        }),
    };
    for text in [
        "11 96 01 80 a3 78 79 7a a6 6d 65 74 68 6f 64 91 2a 90",
        "11960180a378797aa66d6574686f64912a90",
        "0x11,0x96,0x01,0x80,0xa3,0x78,0x79,0x7a,0xa6,0x6d,0x65,0x74,0x68,0x6f,0x64,0x91,0x2a,0x90",
        "11-96-01-80-A3-78-79-7A-A6\n6D-65-74-68-6F-64-91-2A-90",
        r"\x11\x96\x01\x80\xa3\x78\x79\x7a\xa6\x6d\x65\x74\x68\x6f\x64\x91\x2a\x90",
        "EZYBgKN4eXqmbWV0aG9kkSqQ",
        "{\"type\":1,\"invocationId\":\"xyz\",\"target\":\"method\",\"arguments\":[42]}\u{1e}",
    ] {
        assert_eq!(one(text), expected, "{text}");
    }
}

#[test]
fn every_kind_of_message_is_read() {
    let read = |hex: &str| {
        let message = one(hex);
        (message.kind, message.content)
    };
    let cases = [
        (
            "19 96 01 82 a1 78 a1 79 a1 7a a1 7a a3 78 79 7a a6 6d 65 74 68 6f 64 91 2a 90",
            MessageKind::Invocation,
            json!({"type": 1, "headers": {"x": "y", "z": "z"}, "invocationId": "xyz",
                "target": "method", "arguments": [42]}),
        ),
        (
            "08 94 02 80 a3 78 79 7a 2a",
            MessageKind::StreamItem,
            json!({"type": 2, "invocationId": "xyz", "item": 42}),
        ),
        (
            "0e 95 03 80 a3 78 79 7a 01 a5 45 72 72 6f 72",
            MessageKind::Completion,
            json!({"type": 3, "invocationId": "xyz", "error": "Error"}),
        ),
        (
            "08 94 03 80 a3 78 79 7a 02",
            MessageKind::Completion,
            json!({"type": 3, "invocationId": "xyz"}),
        ),
        (
            "09 95 03 80 a3 78 79 7a 03 2a",
            MessageKind::Completion,
            json!({"type": 3, "invocationId": "xyz", "result": 42}),
        ),
        (
            "11 96 04 80 a3 78 79 7a a6 6d 65 74 68 6f 64 91 2a 90",
            MessageKind::StreamInvocation,
            json!({"type": 4, "invocationId": "xyz", "target": "method", "arguments": [42]}),
        ),
        (
            "07 93 05 80 a3 78 79 7a",
            MessageKind::CancelInvocation,
            json!({"type": 5, "invocationId": "xyz"}),
        ),
        ("02 91 06", MessageKind::Ping, json!({"type": 6})),
        (
            "07 93 07 a3 78 79 7a c3",
            MessageKind::Close,
            json!({"type": 7, "error": "xyz", "allowReconnect": true}),
        ),
        (
            "04 92 08 cc 24",
            MessageKind::Ack,
            json!({"type": 8, "sequenceId": 36}),
        ),
        (
            "04 92 09 cc 24",
            MessageKind::Sequence,
            json!({"type": 9, "sequenceId": 36}),
        ),
    ];
    for (hex, kind, content) in cases {
        assert_eq!(read(hex), (kind, content), "{hex}");
    }
}

#[test]
fn a_recording_starts_with_the_handshake_and_may_be_cut_off() {
    use MessageKind::{Handshake, Ping};
    let handshake = b"{\"protocol\":\"blazorpack\",\"version\":1}\x1e";
    let rest = "7b7d1e 029106 029106 11960180a3";
    let decoded = decode(&format!("{} {rest}", hex(handshake))).unwrap();
    let kinds: Vec<_> = decoded
        .messages
        .iter()
        .map(|message| message.kind)
        .collect();
    assert_eq!(kinds, [Handshake, Handshake, Ping, Ping]);
    assert_eq!(decoded.messages[0].content["protocol"], "blazorpack");
    assert_eq!(decoded.unread_bytes, 5);

    // JSON whose separators got lost while copying.
    let decoded = decode(r#"{"type":6}{"type":7} {"type":"#).unwrap();
    assert_eq!(decoded.messages.len(), 2);
    assert_eq!(decoded.unread_bytes, 8);
}

#[test]
fn other_texts_are_refused() {
    for (text, error) in [
        ("", SignalRError::Encoding),
        ("no message!", SignalRError::Encoding),
        ("abc", SignalRError::NoMessages),
        ("ff ff ff ff ff ff", SignalRError::NoMessages),
        // Not an array, of an unknown type, more than the length says.
        ("01 2a", SignalRError::NoMessages),
        ("02 91 2a", SignalRError::NoMessages),
        ("03 91 06 06", SignalRError::NoMessages),
        ("{\"name\": 1}", SignalRError::NoMessages),
        ("{\"type\": 77}", SignalRError::NoMessages),
        ("{", SignalRError::NoMessages),
    ] {
        assert_eq!(decode(text), Err(error), "{text}");
    }
}

#[test]
fn values_json_does_not_know_stay_recognisable() {
    let message = call(
        "Upload",
        vec![
            rmpv::Value::Binary(vec![1, 2, 3]),
            rmpv::Value::Ext(-1, vec![0]),
            rmpv::Value::F32(1.5),
            rmpv::Value::F64(2.5),
            (-3).into(),
            true.into(),
            rmpv::Value::Nil,
            rmpv::Value::Map(vec![(1.into(), "one".into())]),
        ],
    );
    assert_eq!(
        message.content["arguments"],
        json!([
            {"bytes": 3, "base64": "AQID"},
            {"extension": -1, "value": {"bytes": 1, "base64": "AA=="}},
            1.5, 2.5, -3, true, null, {"1": "one"}
        ])
    );
}

#[test]
fn a_click_in_a_blazor_app_shows_its_event() {
    let args = r#"[{"eventHandlerId":3,"eventName":"click"},{"button":0}]"#;
    let message = call(
        "BeginInvokeDotNetFromJS",
        vec![
            "1".into(),
            rmpv::Value::Nil,
            "DispatchEventAsync".into(),
            1.into(),
            args.into(),
        ],
    );
    assert_eq!(message.about.as_deref(), Some("click"));
    assert_eq!(
        message.content["arguments"],
        json!({
            "callId": "1",
            "assemblyName": null,
            "methodIdentifier": "DispatchEventAsync",
            "dotNetObjectId": 1,
            "args": [{"eventHandlerId": 3, "eventName": "click"}, {"button": 0}]
        })
    );
}

#[test]
fn calls_of_blazor_say_what_they_run() {
    let null = || rmpv::Value::Nil;
    let method = vec![
        "1".into(),
        "Shop".into(),
        "Buy".into(),
        null(),
        "[7]".into(),
    ];
    let method = call("BeginInvokeDotNetFromJS", method);
    assert_eq!(method.about.as_deref(), Some("Buy"));
    let script = call("JS.BeginInvokeJS", vec![2.into(), "alert".into()]);
    assert_eq!(script.about.as_deref(), Some("alert"));
    assert_eq!(call("JS.Error", vec!["x".into()]).about, None);
}

#[test]
fn unexpected_arguments_of_blazor_stay_as_they_are() {
    // Not JSON after all, too many, none.
    let error = call(
        "JS.EndInvokeDotNet",
        vec!["1".into(), false.into(), "Oops".into()],
    );
    assert_eq!(error.content["arguments"]["result"], "Oops");
    let more = call("ConnectCircuit", vec!["id".into(), 1.into()]);
    assert_eq!(more.content["arguments"], json!(["id", 1]));
    assert_eq!(call("PauseCircuit", vec![]).content["arguments"], json!([]));
    let batch = call(
        "JS.RenderBatch",
        vec![1.into(), rmpv::Value::Binary(vec![9; 24])],
    );
    assert_eq!(batch.content["arguments"]["batch"]["bytes"], 24);
}

#[test]
fn every_call_of_blazor_has_names_for_its_arguments() {
    for target in [
        "StartCircuit",
        "ConnectCircuit",
        "ResumeCircuit",
        "UpdateRootComponents",
        "BeginInvokeDotNetFromJS",
        "EndInvokeJSFromDotNet",
        "ReceiveByteArray",
        "ReceiveJSDataChunk",
        "OnRenderCompleted",
        "OnLocationChanged",
        "OnLocationChanging",
        "JS.AttachComponent",
        "JS.BeginInvokeJS",
        "JS.EndInvokeDotNet",
        "JS.ReceiveByteArray",
        "JS.BeginTransmitStream",
        "JS.SavePersistedState",
        "JS.RenderBatch",
        "JS.EndUpdateRootComponents",
        "JS.EndLocationChanging",
        "JS.Error",
    ] {
        let arguments = call(target, vec!["x".into()]).content["arguments"].clone();
        assert!(arguments.is_object(), "{target}: {arguments}");
    }
}

/// Builds a render batch like Blazor's `RenderBatchWriter`.
#[derive(Default)]
struct BatchWriter {
    components: Vec<(i32, Vec<[i32; 4]>)>,
    frames: Vec<[i32; 5]>,
    disposed: Vec<i32>,
    handlers: Vec<u64>,
    strings: Vec<&'static str>,
    utf16: bool,
}

impl BatchWriter {
    fn text(&mut self, text: &'static str) -> i32 {
        self.strings.push(text);
        i32::try_from(self.strings.len()).unwrap() - 1
    }

    fn write(&self) -> Vec<u8> {
        fn push(bytes: &mut Vec<u8>, number: i32) {
            bytes.extend(number.to_le_bytes());
        }
        let position = |bytes: &Vec<u8>| i32::try_from(bytes.len()).unwrap();
        let count = |length: usize| i32::try_from(length).unwrap();
        let mut bytes = Vec::new();
        let mut footer = Vec::new();
        let mut starts = Vec::new();
        for (id, edits) in &self.components {
            starts.push(position(&bytes));
            push(&mut bytes, *id);
            push(&mut bytes, count(edits.len()));
            edits.iter().flatten().for_each(|n| push(&mut bytes, *n));
        }
        footer.push(position(&bytes));
        push(&mut bytes, count(starts.len()));
        for n in &starts {
            push(&mut bytes, *n);
        }
        footer.push(position(&bytes));
        push(&mut bytes, count(self.frames.len()));
        self.frames
            .iter()
            .flatten()
            .for_each(|n| push(&mut bytes, *n));
        footer.push(position(&bytes));
        push(&mut bytes, count(self.disposed.len()));
        self.disposed.iter().for_each(|n| push(&mut bytes, *n));
        footer.push(position(&bytes));
        push(&mut bytes, count(self.handlers.len()));
        self.handlers
            .iter()
            .for_each(|n| bytes.extend(n.to_le_bytes()));
        let mut starts = Vec::new();
        for text in &self.strings {
            starts.push(position(&bytes));
            if self.utf16 {
                push(&mut bytes, count(text.encode_utf16().count()));
                bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
            } else {
                push_length(&mut bytes, text.len());
                bytes.extend(text.as_bytes());
            }
        }
        footer.push(position(&bytes));
        for n in &starts {
            push(&mut bytes, *n);
        }
        for n in &footer {
            push(&mut bytes, *n);
        }
        bytes
    }

    fn read(&self) -> serde_json::Value {
        let data = rmpv::Value::Binary(self.write());
        call("JS.RenderBatch", vec![7.into(), data]).content["arguments"]["batch"].clone()
    }
}

/// `<p class="a &quot;b&quot;">1 &lt; 2<br></p>` and what else a frame can be.
fn page(utf16: bool) -> BatchWriter {
    let mut batch = BatchWriter {
        utf16,
        ..BatchWriter::default()
    };
    let div = batch.text("div");
    let class = batch.text("class");
    let value = batch.text("a \"grün\"");
    let onclick = batch.text("onclick");
    let disabled = batch.text("disabled");
    let empty = batch.text("");
    let text = batch.text("1 < 2 & 3");
    let br = batch.text("br");
    let markup = batch.text("<b>bold</b>");
    batch.frames = vec![
        [1, 11, div, 0, 0],
        [3, class, value, 0, 0],
        [3, onclick, -1, 3, 0],
        [3, disabled, empty, 0, 0],
        [2, text, 0, 0, 0],
        [1, 1, br, 0, 0],
        // A component with a parameter, a region, a reference.
        [4, 2, 12, 0, 0],
        [3, class, value, 0, 0],
        [5, 2, 0, 0, 0],
        [8, markup, 0, 0, 0],
        [6, empty, 0, 0, 0],
    ];
    batch
}

#[test]
fn a_render_batch_shows_what_changes_on_the_page() {
    for utf16 in [false, true] {
        let mut batch = page(utf16);
        let name = batch.text("title");
        batch.components = vec![
            (
                5,
                vec![
                    [6, 1, 0, -1],
                    [1, 0, 0, -1],
                    [2, 3, 0, -1],
                    [3, 0, 2, -1],
                    [4, 0, 0, name],
                    [5, 0, 4, -1],
                    [8, 2, 9, -1],
                    [9, 0, 1, -1],
                    [10, 0, 0, -1],
                    [7, 0, 0, -1],
                    [99, 1, 0, -1],
                ],
            ),
            (6, vec![]),
        ];
        batch.disposed = vec![8, 9];
        batch.handlers = vec![2, u64::MAX];
        assert_eq!(
            batch.read(),
            json!({
                "components": [
                    { "component": 5, "edits": [
                        { "edit": "stepIn", "sibling": 1 },
                        { "edit": "prependFrame", "sibling": 0, "html": "<div class=\"a &quot;grün&quot;\" \
                            onclick=\"[event handler 3]\" disabled>1 &lt; 2 &amp; 3<br>\
                            <!-- component 12 --><b>bold</b></div>" },
                        { "edit": "removeFrame", "sibling": 3 },
                        { "edit": "setAttribute", "sibling": 0,
                            "attribute": "onclick=\"[event handler 3]\"" },
                        { "edit": "removeAttribute", "sibling": 0, "attribute": "title" },
                        { "edit": "updateText", "sibling": 0, "text": "1 < 2 & 3" },
                        { "edit": "updateMarkup", "sibling": 2, "html": "<b>bold</b>" },
                        { "edit": "permutationListEntry", "sibling": 0, "to": 1 },
                        { "edit": "permutationListEnd" },
                        { "edit": "stepOut" },
                        { "edit": 99, "sibling": 1 }
                    ]},
                    { "component": 6, "edits": [] }
                ],
                "disposedComponents": [8, 9],
                "disposedEventHandlers": [2, u64::MAX]
            }),
            "utf16: {utf16}"
        );
    }
}

#[test]
fn damaged_batches_stay_bytes() {
    // An element that contains itself over and over, thousands of times.
    let mut bomb = page(false);
    bomb.frames = vec![[1, i32::MAX, 0, 0, 0]; 3000];
    bomb.components = vec![(1, vec![[1, 0, 0, -1]; 3000]); 100];
    assert!(bomb.read()["base64"].is_string());

    // Deep, but not endless.
    let mut deep = page(false);
    deep.frames = (0..1000).map(|at| [1, 1000 - at, 0, 0, 0]).collect();
    deep.components = vec![(1, vec![[1, 0, 0, -1]])];
    let html = deep.read()["components"][0]["edits"][0]["html"].to_string();
    assert!(html.contains('…') && html.contains("</div>"), "{html}");

    // Every byte may be wrong without a crash.
    let mut batch = page(false);
    batch.components = vec![(5, vec![[1, 0, 0, -1], [5, 0, 4, -1]])];
    let bytes = batch.write();
    for at in 0..bytes.len() {
        for wrong in [0, 0x7f, 0x80, 0xff] {
            let mut damaged = bytes.clone();
            damaged[at] = wrong;
            let _ = render_batch::read(&damaged);
        }
        let _ = render_batch::read(&bytes[..at]);
    }
}
