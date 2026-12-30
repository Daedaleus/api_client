use std::time::Duration;

use cdog_app::ports::{ScriptJob, ScriptRequest, ScriptResponse};
use cdog_domain::script::ScriptPhase;

use crate::engine::{Limits, run};

/// Runs `source` on a response with `body`; its log, or why it failed.
fn log(body: &str, source: &str) -> Result<Vec<String>, String> {
    let job = ScriptJob {
        phase: ScriptPhase::PostResponse,
        source: source.into(),
        request: ScriptRequest {
            method: "POST".into(),
            url: "http://localhost".into(),
            headers: Vec::new(),
            body: None,
        },
        response: Some(ScriptResponse {
            status: 200,
            headers: Vec::new(),
            body: body.into(),
            time_ms: 1,
        }),
        variables: Vec::new(),
    };
    let limits = Limits {
        time: Duration::from_secs(20),
        ..Limits::default()
    };
    run(&job, limits)
        .map(|outcome| outcome.logs)
        .map_err(|error| error.to_string())
}

const ENVELOPE: &str = r#"<?xml version="1.0"?>
<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
  <soap:Body><o:Order xmlns:o="urn:o" id='7' o:kind="a&amp;b &gt; c">
    <!-- <item>no</item> -->
    <item>green &#x26; <b>black</b>&#33;</item><item/>
    <item><![CDATA[<raw>]]></item>
  </o:Order></soap:Body>
</soap:Envelope>"#;

#[test]
fn paths_find_elements_without_their_prefix() {
    let source = r"
        const root = res.xml();
        const order = root.find('Body/Order');
        log(root.name, order.name, order.attribute('id'), order.attribute('kind'));
        log(order.attribute('o:kind') === order.attribute('kind'), order.attribute('none'));
        log(order.children.map((child) => child.text));
        log(root.find('/Envelope/soap:Body/Order/item[3]').text);
        log(root.findAll('//item').length, order.findAll('*').length, root.findAll('*/Order').length);
        log(root.find('/Body') === undefined, root.find('//item/b').text, order.find('item[9]'));
        log(order.find('item'));
    ";
    assert_eq!(
        log(ENVELOPE, source).unwrap(),
        [
            "Envelope Order 7 a&b > c",
            "true undefined",
            r#"["green & black!","","<raw>"]"#,
            "<raw>",
            "3 3 1",
            "true black undefined",
            r#""<item> green & black!""#,
        ]
    );
}

#[test]
fn what_is_no_xml_is_an_error() {
    for body in [
        "",
        "{}",
        "<a>",
        "<a></b>",
        "<a/><b/>",
        "<a b=c/>",
        "<a><!-- </a>",
        "</a>",
        "<!DOCTYPE a><a/>",
    ] {
        let error = log(body, "res.xml()").unwrap_err();
        assert!(error.contains("no valid XML"), "{body}: {error}");
    }
    let error = log("<a/>", "res.xml().find('a[b]')").unwrap_err();
    assert!(error.contains("Not a path"), "{error}");
}

#[test]
fn large_and_deep_documents_are_read() {
    let large = format!("<a>{}</a>", "<b c=\"d\">e</b>\n".repeat(20_000));
    let count = "log(res.xml().findAll('//b').length)";
    assert_eq!(log(&large, count).unwrap(), ["20000"]);
    let deep = format!("{}x{}", "<a>".repeat(5000), "</a>".repeat(5000));
    let text = "log(res.xml().text, res.xml().findAll('//a').length)";
    assert_eq!(log(&deep, text).unwrap(), ["x 5000"]);
}

#[test]
fn the_reader_itself_is_out_of_reach() {
    assert_eq!(
        log("<a/>", "log(typeof globalThis.__parseXml)").unwrap(),
        ["undefined"]
    );
}
