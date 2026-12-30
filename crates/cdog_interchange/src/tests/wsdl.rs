use std::path::{Path, PathBuf};

use cdog_domain::collection::{Body, Request};
use cdog_domain::protocol::HttpMethod;

use super::*;
use crate::{ImportFiles, import_collection};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures/wsdl/tea-shop.wsdl")
}

/// The fixture with the files next to it, except those named in `without`.
fn tea_shop(without: &str) -> Imported {
    let read = |path: &Path| std::fs::read_to_string(path).unwrap();
    let location = Url::from_file_path(fixture()).unwrap();
    let mut files = ImportFiles::new(&read(&fixture()), location).unwrap();
    while let Some(location) = files.next_wanted() {
        if without.is_empty() || !location.path().ends_with(without) {
            let text = read(&location.to_file_path().unwrap());
            files.add(location, &text);
        }
    }
    files.import().unwrap()
}

fn requests(items: &[Item]) -> Vec<&Request> {
    let all = items.iter().flat_map(|item| match item {
        Item::Request(request) => vec![request],
        Item::Folder(folder) => requests(&folder.items),
    });
    all.collect()
}

fn text(body: &Body) -> &str {
    match body {
        Body::Text(text) => text,
        other => panic!("expected text, got {other:?}"),
    }
}

/// A description with `types` in one schema and the rest of `definitions`.
fn description(schema: &str, definitions: &str) -> String {
    format!(
        r#"<definitions xmlns="http://schemas.xmlsoap.org/wsdl/" targetNamespace="urn:a"
          xmlns:a="urn:a" xmlns:x="http://www.w3.org/2001/XMLSchema"
          xmlns:s="http://schemas.xmlsoap.org/wsdl/soap/">
          <types><x:schema targetNamespace="urn:a">{schema}</x:schema></types>{definitions}
        </definitions>"#
    )
}

/// An operation with the element `Ask` as its only message.
const ASK: &str = r#"
    <message name="M"><part name="p" element="a:Ask"/></message>
    <portType name="P"><operation name="Ask"><input message="a:M"/></operation></portType>
    <binding name="B" type="a:P"><s:binding/>
      <operation name="Ask"><input><s:body use="literal"/></input></operation>
    </binding>"#;

fn asked(schema: &str) -> String {
    let imported = import_collection(&description(schema, ASK)).unwrap();
    text(&requests(&imported.collection.items)[0].body).to_owned()
}

#[test]
fn a_service_becomes_a_collection_with_a_folder_per_port() {
    let imported = tea_shop("");
    let collection = &imported.collection;
    assert_eq!(collection.name, "TeaShopService");
    assert_eq!(collection.docs, "Tea by the cup.");
    assert_eq!(
        collection.variables,
        [Variable::plain("baseUrl", "http://tea.example:8080")]
    );
    let folders: Vec<_> = collection.items.iter().map(Item::name).collect();
    assert_eq!(folders, ["OrdersSoap", "OrdersSoap12"]);
    let requests = requests(&collection.items);
    let urls: Vec<_> = requests.iter().map(|it| it.url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "{{baseUrl}}/Orders.asmx",
            "{{baseUrl}}/Orders.asmx",
            "https://other.example/Orders.asmx"
        ]
    );
    let skipped: Vec<_> = imported.skipped.into_iter().map(|it| it.what).collect();
    assert_eq!(skipped, [SkippedKind::RequestKind("OrdersHttpGet".into())]);
}

#[test]
fn an_operation_gets_a_complete_envelope() {
    let imported = tea_shop("");
    let order = requests(&imported.collection.items)[0];
    assert_eq!(order.name, "PlaceOrder");
    assert_eq!(order.method, HttpMethod::Post);
    let headers: Vec<_> = order
        .headers
        .iter()
        .map(|header| (header.name.as_str(), header.value.as_str()))
        .collect();
    assert_eq!(
        headers,
        [
            ("content-type", "text/xml; charset=utf-8"),
            ("SOAPAction", "\"urn:tea:PlaceOrder\"")
        ]
    );
    assert_eq!(
        text(&order.body),
        r#"<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/" xmlns:ns="urn:tea:orders" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <soap:Header>
    <ns:Session>string</ns:Session>
  </soap:Header>
  <soap:Body>
    <ns:PlaceOrder channel="a &amp; b">
      <ns:tea>green</ns:tea>
      <ns:cups>2</ns:cups>
      <ns:note>string</ns:note>
      <ns:topping>
        <ns:name>string</ns:name>
      </ns:topping>
      <ns:card>string</ns:card>
      <ns:customer xsi:type="ns:Member">
        <ns:id>0</ns:id>
        <ns:percent>0</ns:percent>
      </ns:customer>
    </ns:PlaceOrder>
  </soap:Body>
</soap:Envelope>
"#
    );
    let answer = &order.examples[0];
    assert!(
        answer
            .body
            .contains(r#"<ns:price currency="string">0</ns:price>"#)
    );
    assert!(
        answer
            .body
            .contains("<ns:ready>2024-01-01T00:00:00Z</ns:ready>")
    );
}

#[test]
fn the_docs_list_fields_values_and_faults() {
    let imported = tea_shop("");
    let docs = &requests(&imported.collection.items)[0].docs;
    for part in [
        "Orders a tea.\n\n**Fields**",
        "| `tea` \\* | Tea | `green`, `black` | What to brew |",
        "| `note` | string |",
        "| `topping` | Topping (list) |",
        "| `cash` | boolean |",
        "| `topping/name` \\* |",
        "| `@trace` | string |",
        "**Response**",
        "**Faults:** `SoldOut`",
    ] {
        assert!(docs.contains(part), "{part} is missing in\n{docs}");
    }
}

#[test]
fn soap_1_2_names_the_action_in_the_content_type() {
    let imported = tea_shop("");
    let order = requests(&imported.collection.items)[2];
    assert_eq!(order.headers.len(), 1);
    assert_eq!(
        order.headers[0].value,
        "application/soap+xml; charset=utf-8; action=\"urn:tea:PlaceOrder\""
    );
    assert_eq!(Version::of_body(&order.body), Some(Version::V12));
}

#[test]
fn an_operation_without_content_has_an_empty_body() {
    let imported = tea_shop("");
    let ping = requests(&imported.collection.items)[1];
    assert!(text(&ping.body).contains("  <soap:Header/>\n  <soap:Body/>\n"));
    assert_eq!(ping.headers[1].value, "\"\"");
}

#[test]
fn missing_files_are_pointed_out() {
    let imported = tea_shop("orders.xsd");
    assert_eq!(
        imported.skipped[0].what,
        SkippedKind::OtherFile("types/orders.xsd".into())
    );
    let order = requests(&imported.collection.items)[0];
    assert!(text(&order.body).contains("<ns:PlaceOrder/>"));
    // Without a place there are no files next to it.
    let alone = import_collection(&std::fs::read_to_string(fixture()).unwrap()).unwrap();
    assert_eq!(alone.skipped, imported.skipped);
}

#[test]
fn files_elsewhere_are_not_asked_for() {
    let schema = r#"
        <x:import schemaLocation="http://elsewhere.example/a.xsd"/>
        <x:import schemaLocation="?xsd=1"/>"#;
    let location = Url::parse("https://a.example/Service.svc?wsdl").unwrap();
    let mut files = ImportFiles::new(&description(schema, ASK), location).unwrap();
    let wanted = files.next_wanted().unwrap();
    assert_eq!(wanted.as_str(), "https://a.example/Service.svc?xsd=1");
    files.add(wanted, "<html>");
    assert_eq!(files.next_wanted(), None);
    let missing = files
        .import()
        .unwrap()
        .skipped
        .into_iter()
        .map(|it| it.what);
    assert_eq!(
        missing.collect::<Vec<_>>(),
        ["http://elsewhere.example/a.xsd", "?xsd=1"].map(|it| SkippedKind::OtherFile(it.into()))
    );
}

#[test]
fn the_rpc_style_wraps_the_parts() {
    let definitions = r#"
        <message name="In"><part name="count" type="x:int"/><part name="extra" type="x:int"/></message>
        <message name="Out"><part name="result" type="a:Result"/></message>
        <portType name="P"><operation name="Add">
          <input name="other" message="a:Out"/></operation><operation name="Add">
          <input name="numbers" message="a:In"/><output message="a:Out"/></operation></portType>
        <binding name="B" type="a:P"><s:binding style="rpc"/><operation name="Add">
          <input name="numbers"><s:body use="literal" namespace="urn:calls" parts="count"/></input>
          <output><s:body use="literal" namespace="urn:calls"/></output></operation></binding>"#;
    let schema = r#"<x:complexType name="Result"><x:all>
        <x:element name="sum" type="x:int"/></x:all></x:complexType>"#;
    let imported = import_collection(&description(schema, definitions)).unwrap();
    assert_eq!(imported.collection.name, "SOAP");
    let requests = requests(&imported.collection.items);
    assert_eq!(requests[0].url, "{{baseUrl}}");
    assert!(
        text(&requests[0].body).contains("    <ns:Add>\n      <count>0</count>\n    </ns:Add>\n")
    );
    let answer = &requests[0].examples[0].body;
    assert!(answer.contains("<ns:AddResponse>\n      <result>\n        <sum>0</sum>"));
}

#[test]
fn values_follow_lists_unions_and_nested_types() {
    let body = asked(
        r#"<x:element name="Ask"><x:complexType><x:sequence>
          <x:element name="list"><x:simpleType><x:list itemType="x:int"/></x:simpleType></x:element>
          <x:element name="union"><x:simpleType>
            <x:union memberTypes="x:date x:int"/></x:simpleType></x:element>
          <x:element name="inline"><x:simpleType><x:restriction>
            <x:simpleType><x:restriction base="x:gYear"/></x:simpleType>
          </x:restriction></x:simpleType></x:element>
          <x:element name="any"/><x:any/>
          <x:element ref="a:Other" minOccurs="0"/><x:element ref="a:Unknown"/>
        </x:sequence><x:attributeGroup ref="a:Flags"/></x:complexType></x:element>
        <x:element name="Other" type="x:time"/>
        <x:attributeGroup name="Flags">
          <x:attribute name="on" type="x:boolean" use="required"/>
          <x:attribute name="old" use="prohibited"/></x:attributeGroup>"#,
    );
    for part in [
        "<ns:Ask on=\"false\">",
        "<list>0</list>",
        "<union>2024-01-01</union>",
        "<inline>2024</inline>",
        "<any/>",
        "<ns:Other>00:00:00Z</ns:Other>",
    ] {
        assert!(body.contains(part), "{part} is missing in\n{body}");
    }
    assert!(!body.contains("Unknown") && !body.contains("old"));
}

#[test]
fn values_keep_to_the_restrictions_of_their_type() {
    let restricted = |name: &str, base: &str, facets: &str| {
        format!(
            r#"<x:element name="{name}"><x:simpleType><x:restriction base="{base}">{facets}
              </x:restriction></x:simpleType></x:element>"#
        )
    };
    let hex = r"[\da-fA-F]";
    let guid =
        format!(r#"<x:pattern value="{hex}{{8}}-{hex}{{4}}-{hex}{{4}}-{hex}{{4}}-{hex}{{12}}"/>"#);
    let elements = [
        restricted("id", "x:string", &guid),
        restricted("from", "x:int", r#"<x:minInclusive value="18"/>"#),
        restricted("above", "x:int", r#"<x:minInclusive value="-5"/>"#),
        restricted("code", "x:string", r#"<x:length value="2"/>"#),
        restricted("long", "x:string", r#"<x:minLength value="8"/>"#),
        restricted("short", "x:string", r#"<x:maxLength value="3"/>"#),
        restricted("day", "x:date", r#"<x:pattern value=".*"/>"#),
    ];
    let body = asked(&format!(
        r#"<x:element name="Ask"><x:complexType><x:sequence>{}</x:sequence></x:complexType></x:element>"#,
        elements.concat()
    ));
    for value in [
        ">00000000-0000-0000-0000-000000000000</",
        ">18</",
        ">0</",
        ">st</",
        ">stringst</",
        ">str</",
        ">2024-01-01</",
    ] {
        assert!(body.contains(value), "{value} in {body}");
    }
}

#[test]
fn schemas_that_go_in_circles_come_to_an_end() {
    // Needed within itself: nothing valid can be written, but it ends.
    let itself = asked(
        r#"<x:element name="Ask" type="a:T"/><x:complexType name="T"><x:sequence>
        <x:element name="again" type="a:T"/></x:sequence></x:complexType>"#,
    );
    assert!(itself.contains("<again/>"));
    let base = r#"<x:element name="Ask" type="a:A"/>
        <x:complexType name="A"><x:complexContent><x:extension base="a:B"/></x:complexContent>
        </x:complexType><x:complexType name="B"><x:complexContent><x:extension base="a:A"/>
        </x:complexContent></x:complexType>"#;
    assert!(asked(base).contains("<ns:Ask/>"));
    // Every group uses the next one twice.
    let groups: Vec<String> = (0..60)
        .map(|index| {
            let next = format!(r#"<x:group ref="a:G{}"/>"#, index + 1);
            format!(r#"<x:group name="G{index}"><x:sequence>{next}{next}</x:sequence></x:group>"#)
        })
        .collect();
    let ask =
        r#"<x:element name="Ask"><x:complexType><x:group ref="a:G0"/></x:complexType></x:element>"#;
    assert!(asked(&format!("{ask}{}", groups.concat())).contains("<ns:Ask/>"));
    // Many types, each with two of the next one.
    let types: Vec<String> = (0..30)
        .map(|index| {
            let next = format!(r#"type="a:T{}"/>"#, index + 1);
            format!(
                r#"<x:complexType name="T{index}"><x:sequence>
                <x:element name="l" {next}<x:element name="r" {next}</x:sequence></x:complexType>"#
            )
        })
        .collect();
    let ask = r#"<x:element name="Ask" type="a:T0"/>"#;
    assert!(asked(&format!("{ask}{}", types.concat())).len() < 200_000);
}

#[test]
fn what_is_no_soap_description_is_refused() {
    let error = |text: &str| import_collection(text).unwrap_err();
    assert_eq!(error("<a/>"), ImportError::Unknown);
    assert!(matches!(error("<html><br>"), ImportError::Parse(_)));
    assert_eq!(
        error(r#"<description xmlns="http://www.w3.org/ns/wsdl"/>"#),
        ImportError::NewWsdl
    );
    assert_eq!(error(&description("", "")), ImportError::NoSoap);
    // Entities could make a small file huge.
    let entity = r#"<!DOCTYPE a [<!ENTITY b "c">]><a>&b;</a>"#;
    assert!(matches!(error(entity), ImportError::Parse(_)));
}

#[test]
fn ws_security_is_pointed_out() {
    let policy = r#"<p:TransportBinding
        xmlns:p="http://docs.oasis-open.org/ws-sx/ws-securitypolicy/200702"/>"#;
    let schema = r#"<x:element name="Ask" type="x:int"/>"#;
    let text = description(schema, &format!("{ASK}{policy}"));
    let imported = import_collection(&text).unwrap();
    assert_eq!(
        imported.skipped[0].what,
        SkippedKind::Auth("WS-Security".into())
    );
}

#[test]
fn updates_tell_operations_at_one_address_apart() {
    use crate::update::{NoteKind, source_of, update};
    let operation = |name: &str| ASK.replace(r#"name="Ask""#, &format!(r#"name="{name}""#));
    let schema = r#"<x:element name="Ask" type="x:int"/>"#;
    let import = |name: &str| {
        let text = description(schema, &operation(name));
        import_collection(&text).unwrap().collection
    };
    let old = import("Old");
    let known = source_of(&old);
    let kinds = |new: &str| {
        let update = update(
            &old,
            &known,
            &import(new),
            &std::collections::HashSet::new(),
        );
        update.notes.iter().map(|it| it.kind).collect::<Vec<_>>()
    };
    assert_eq!(kinds("Old"), []);
    // As recorded by version 0.6, e.g. for a Postman collection with SOAP.
    let mut unmarked = known.clone();
    unmarked[0].key = "POST {{baseUrl}}".into();
    let update_from_old = update(&old, &unmarked, &old, &std::collections::HashSet::new());
    assert_eq!(update_from_old.notes, []);
    assert_eq!(kinds("New"), [NoteKind::Added, NoteKind::Gone]);
}
