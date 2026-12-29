use ac_domain::collection::ItemId;

use super::*;

fn source() -> ImportSource {
    ImportSource {
        url: Some("https://shop.example/openapi.json".into()),
        requests: vec![SourceRequest {
            key: "GET {{baseUrl}}/pets".into(),
            id: ItemId::new(),
            fingerprints: Fingerprints::new(|field| format!("{}-1", field.as_str())),
        }],
    }
}

#[test]
fn a_source_is_read_as_written() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(read_import_source(dir.path()).unwrap(), None);
    write_import_source(dir.path(), &source_without_requests()).unwrap();
    assert_eq!(
        read_import_source(dir.path()).unwrap(),
        Some(source_without_requests())
    );
    let source = source();
    write_import_source(dir.path(), &source).unwrap();
    assert_eq!(read_import_source(dir.path()).unwrap(), Some(source));
    let text = std::fs::read_to_string(dir.path().join(SOURCE_FILE)).unwrap();
    assert!(text.contains("key = \"GET {{baseUrl}}/pets\""), "{text}");
    assert!(text.contains("body = \"body-1\""), "{text}");
}

fn source_without_requests() -> ImportSource {
    ImportSource::default()
}

#[test]
fn damaged_and_newer_files_are_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(SOURCE_FILE);
    let entry = "format = \"api-client/source\"\nversion = 1\n[[requests]]\n";
    for text in [
        "not toml [".to_owned(),
        "format = \"api-client/source\"\nversion = 99\n".to_owned(),
        format!("{entry}id = \"0193a8f2-7c1e-7b40-9d3a-5f2c8e1b4a70\"\n"),
        format!("{entry}key = \"GET /\"\nid = \"x\"\n"),
    ] {
        std::fs::write(&file, &text).unwrap();
        assert!(read_import_source(dir.path()).is_err(), "{text}");
        assert!(write_import_source(dir.path(), &source()).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    }
}
