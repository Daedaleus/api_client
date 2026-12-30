use cdog_domain::collection::{Item, Request};
use url::Url;

use super::ImportFiles;
use crate::import::{Imported, SkippedKind};

const ROOT: &str = "https://shop.example/docs/openapi.yaml";

/// Imports `root` with the files it may read out of `others` (by address);
/// the second part is what was asked for.
fn import(location: &str, root: &str, others: &[(&str, &str)]) -> (Imported, Vec<String>) {
    let mut files = ImportFiles::new(root, Url::parse(location).unwrap()).unwrap();
    let mut asked = Vec::new();
    while let Some(url) = files.next_wanted() {
        asked.push(url.to_string());
        if let Some((_, text)) = others.iter().find(|(address, _)| *address == url.as_str()) {
            files.add(url, text);
        }
    }
    (files.import().unwrap(), asked)
}

fn first_request(imported: &Imported) -> &Request {
    match &imported.collection.items[0] {
        Item::Request(request) => request,
        Item::Folder(_) => panic!("expected a request"),
    }
}

fn body(request: &Request) -> String {
    format!("{:?}", request.body)
}

#[test]
fn parts_in_other_files_are_read_with_the_files_they_refer_to() {
    let root = "
openapi: 3.0.3
info: {title: Shop}
servers: [{url: /api}]
paths:
  /pets: {$ref: 'paths/pets.yaml'}
components:
  schemas:
    Id: {type: string, example: p-1}
";
    let pets = "
post:
  summary: Add a pet
  requestBody:
    content:
      application/json:
        schema: {$ref: '../schemas/Pet.yaml'}
";
    let pet = "
type: object
properties:
  id: {$ref: '../openapi.yaml#/components/schemas/Id'}
  owner: {$ref: 'people.json#/Owner'}
  kind: {$ref: '#/$defs/Kind'}
$defs:
  Kind: {type: string, enum: [cat, dog]}
";
    let people = r#"{"Owner": {"type": "string", "example": "Alice"}}"#;
    let (imported, asked) = import(
        ROOT,
        root,
        &[
            ("https://shop.example/docs/paths/pets.yaml", pets),
            ("https://shop.example/docs/schemas/Pet.yaml", pet),
            ("https://shop.example/docs/schemas/people.json", people),
        ],
    );
    assert_eq!(asked.len(), 3, "each once, the description itself never");
    let request = first_request(&imported);
    assert_eq!(request.name, "Add a pet");
    let body = body(request);
    for value in ["p-1", "Alice", "cat"] {
        assert!(body.contains(value), "{value} missing in {body}");
    }
    assert_eq!(imported.skipped, []);
    let base_url = &imported.collection.variables[0].value;
    assert_eq!(base_url, "https://shop.example/api");
}

#[test]
fn files_with_the_same_name_and_whole_sections_are_kept_apart() {
    let root = "
openapi: 3.0.3
info: {title: Shop}
paths: {$ref: paths.yaml}
components: {schemas: {$ref: a/index.yaml}}
";
    let paths = "
/a:
  post:
    requestBody:
      content:
        application/json:
          schema:
            properties:
              a: {$ref: a/index.yaml#/A}
              b: {$ref: b/index.yaml#/B}
              c: {$ref: 'openapi.yaml#/components/schemas/A'}
";
    let (imported, _) = import(
        ROOT,
        root,
        &[
            ("https://shop.example/docs/paths.yaml", paths),
            (
                "https://shop.example/docs/a/index.yaml",
                "A: {type: string, example: one}",
            ),
            (
                "https://shop.example/docs/b/index.yaml",
                "B: {type: string, example: two}",
            ),
        ],
    );
    let body = body(first_request(&imported));
    assert_eq!(body.matches("one").count(), 2, "{body}");
    assert!(body.contains("two"), "{body}");
}

#[test]
fn only_files_next_to_the_description_are_asked_for() {
    let refer = |targets: &[&str]| {
        let list: Vec<String> = targets.iter().map(|t| format!("{{$ref: '{t}'}}")).collect();
        format!(
            "openapi: 3.0.3\ninfo: {{title: Shop}}\npaths:\n  /a: {{get: {{parameters: [{}]}}}}",
            list.join(", ")
        )
    };
    let root = refer(&[
        "https://other.example/x.yaml#/A",
        "http://shop.example/x.yaml",
        "//evil.example/x.yaml",
        "https://shop.example:8443/x.yaml",
        "same.yaml",
        "#/components/parameters/Page",
    ]);
    let (imported, asked) = import(ROOT, &root, &[]);
    assert_eq!(asked, ["https://shop.example/docs/same.yaml"]);
    assert_eq!(imported.skipped.len(), 5, "what is missing is pointed out");
    assert!(
        imported
            .skipped
            .iter()
            .any(|skipped| skipped.what == SkippedKind::OtherFile("same.yaml".into()))
    );

    let root = refer(&[
        "https://shop.example/x.yaml",
        "//server/share/x.yaml",
        "\\\\server\\share\\x.yaml",
        "/etc/x.yaml",
        "C:/x.yaml",
        "file:///C:/x.yaml",
        "../../.ssh/id_rsa",
        "../common/x.yaml",
    ]);
    let (_, asked) = import("file:///C:/work/api/openapi.yaml", &root, &[]);
    assert_eq!(asked, ["file:///C:/work/common/x.yaml"]);
}

#[test]
fn files_that_cannot_be_read_do_not_stop_the_import() {
    let root = "
openapi: 3.0.3
info: {title: Shop}
paths:
  /a: {get: {responses: {'200': {$ref: broken.yaml}}}}
";
    let broken = "https://shop.example/docs/broken.yaml";
    let (imported, _) = import(ROOT, root, &[(broken, "a: [")]);
    assert_eq!(
        imported.skipped[0].what,
        SkippedKind::OtherFile("broken.yaml".into())
    );
    assert!(ImportFiles::new("a: [", Url::parse(ROOT).unwrap()).is_err());
}

#[test]
fn swagger_2_schemas_in_other_files_are_converted_too() {
    let root = "
swagger: '2.0'
info: {title: Shop}
paths:
  /a:
    post:
      parameters:
        - {name: body, in: body, schema: {$ref: 'models.yaml#/definitions/Pet'}}
definitions:
  Id: {type: string, x-example: p-1}
";
    let models = "
definitions:
  Pet:
    properties:
      id: {$ref: 'openapi.yaml#/definitions/Id'}
      tags: {type: array, items: {$ref: '#/definitions/Tag'}}
  Tag: {type: string, x-example: small}
";
    let (imported, _) = import(
        ROOT,
        root,
        &[("https://shop.example/docs/models.yaml", models)],
    );
    let body = body(first_request(&imported));
    assert!(body.contains("p-1") && body.contains("small"), "{body}");
}

#[test]
fn other_formats_ask_for_nothing() {
    let postman = r#"{"info": {"name": "Shop", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
        "item": [{"name": "a", "request": {"url": "http://a", "method": "GET"}, "$ref": "x.json"}]}"#;
    let (imported, asked) = import(ROOT, postman, &[]);
    assert_eq!(imported.collection.name, "Shop");
    assert_eq!(asked, Vec::<String>::new());
}
