use super::*;
use crate::view::{FormFieldDraft, HeaderDraft, MultipartFieldDraft, ParamDraft};

fn json(content: &str) -> OutgoingRequest {
    OutgoingRequest {
        body: BodyDraft::Json {
            content: content.into(),
        },
        ..OutgoingRequest::get("{{baseUrl}}/pets/:id?page=1&flag&q=a#top")
    }
}

/// Every place with its name and what is there, short.
fn names(request: &OutgoingRequest) -> Vec<String> {
    let places = places(request);
    let names = places
        .iter()
        .map(|it| format!("{}={}", it.name, it.current));
    names.collect()
}

/// The request with `value` at the place called `name`.
fn tried(mut request: OutgoingRequest, name: &str, value: &str) -> OutgoingRequest {
    let place = places(&request).into_iter().find(|it| it.name == name);
    put(&mut request, &place.unwrap().place, value).unwrap();
    request
}

fn body(request: &OutgoingRequest) -> &str {
    match &request.body {
        BodyDraft::Json { content } => content,
        other => panic!("{other:?}"),
    }
}

#[test]
fn lists_every_place_with_what_is_there() {
    let mut request = json(r#"{"id": 1, "tags": ["{{tag}}", null], "a/b": {"x": "{{$uuid}}"}}"#);
    request.path_params = vec![ParamDraft {
        name: "id".into(),
        value: "7".into(),
    }];
    let header = |name: &str, enabled| HeaderDraft {
        name: name.into(),
        value: "h".into(),
        enabled,
    };
    request.headers = vec![header("X-Off", false), header("X-On", true)];
    assert_eq!(
        names(&request),
        [
            "id=7",
            "page=1",
            "flag=",
            "q=a",
            "baseUrl=",
            "tag=",
            "X-On=h",
            "/id=1",
            "/tags/0={{tag}}",
            "/tags/1=null",
            "/a~1b/x={{$uuid}}",
        ]
    );
    assert_eq!(places(&request)[6].place, TryPlace::Header { index: 1 });
    assert_eq!(names(&json("{ broken")).len(), 4);
}

#[test]
fn only_texts_of_a_form_take_values() {
    let mut request = OutgoingRequest::get("http://localhost");
    request.body = BodyDraft::Form {
        fields: vec![FormFieldDraft {
            name: "user".into(),
            value: "u".into(),
            enabled: true,
        }],
    };
    assert_eq!(names(&request), ["user=u"]);
    let field = |file| MultipartFieldDraft {
        name: format!("file {file}"),
        value: "v".into(),
        enabled: true,
        file,
    };
    request.body = BodyDraft::Multipart {
        fields: vec![field(true), field(false)],
    };
    assert_eq!(names(&request), ["file false=v"]);
    let tried = tried(request, "file false", "x");
    let BodyDraft::Multipart { fields } = &tried.body else {
        panic!("{:?}", tried.body);
    };
    assert_eq!(fields[1].value, PLACEHOLDER);
    assert_eq!(tried.overrides, [(VARIABLE.to_owned(), "x".to_owned())]);
}

#[test]
fn a_variable_is_overridden_and_a_parameter_replaced() {
    let request = tried(json("{}"), "baseUrl", "http://other");
    assert_eq!(request.overrides[0].0, "baseUrl");

    let request = tried(json("{}"), "flag", "x");
    assert_eq!(
        request.url,
        "{{baseUrl}}/pets/:id?page=1&flag={{cdogTriedValue}}&q=a#top"
    );
}

#[test]
fn a_value_in_json_keeps_the_kind_of_what_was_there() {
    let source = r#"{"id": 1, "name": "Tom"}"#;
    let request = tried(json(source), "/id", "2");
    assert!(body(&request).contains("\"id\": {{cdogTriedValue}}"));
    assert_eq!(request.overrides[0].1, "2");
    // Text where a number was, and a quote in it.
    assert_eq!(
        tried(json(source), "/id", "a\"b").overrides[0].1,
        r#""a\"b""#
    );
    // A number where text was stays text.
    assert_eq!(tried(json(source), "/name", "2").overrides[0].1, "\"2\"");
}

#[test]
fn a_place_that_is_gone_is_an_error() {
    let gone = [
        TryPlace::Path { name: "x".into() },
        TryPlace::Query { index: 9 },
        TryPlace::Header { index: 0 },
        TryPlace::Field { index: 0 },
        TryPlace::Json {
            pointer: "/x".into(),
        },
    ];
    for place in gone {
        let result = put(&mut json("{}"), &place, "1");
        assert_eq!(result, Err(AppError::TryPlaceGone), "{place:?}");
    }
    let mut without_body = OutgoingRequest::get("http://localhost");
    let pointer = String::new();
    let result = put(&mut without_body, &TryPlace::Json { pointer }, "1");
    assert_eq!(result, Err(AppError::TryPlaceGone));
}
