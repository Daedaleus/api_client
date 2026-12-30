use super::*;

const EXAMPLE: &str = r##"{
  "format": "cdog/schema",
  "version": 1,
  "requests": {
    "0193a8f2-7c1e-7b40-9d3a-5f2c8e1b4a77": {
      "name": "List pets",
      "responses": {
        "200": {
          "schema": {
            "$ref": "#/components/schemas/Pet"
          }
        },
        "404": {}
      }
    }
  },
  "definitions": {
    "#/components/schemas/Pet": {
      "type": "object"
    }
  }
}
"##;

fn with_file(text: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(SCHEMA_FILE), text).unwrap();
    dir
}

#[test]
fn writes_what_it_read() {
    let dir = with_file(EXAMPLE);
    let contract = read_contract(dir.path()).unwrap().unwrap();
    assert_eq!(contract.requests.len(), 1);
    write_contract(dir.path(), &contract).unwrap();
    let written = std::fs::read_to_string(dir.path().join(SCHEMA_FILE)).unwrap();
    assert_eq!(written, EXAMPLE);
}

#[test]
fn nothing_is_documented_without_a_file() {
    let dir = tempfile::tempdir().unwrap();
    assert!(read_contract(dir.path()).unwrap().is_none());
}

#[test]
fn a_damaged_or_newer_file_stays_as_it_is() {
    for text in [
        "no JSON",
        "{}",
        r#"{"format": "cdog/schema"}"#,
        r#"{"format": "cdog/schema", "version": 1}"#,
        &EXAMPLE.replace("\"version\": 1", "\"version\": 2"),
    ] {
        let dir = with_file(text);
        assert!(read_contract(dir.path()).is_err(), "{text}");
        assert!(write_contract(dir.path(), &Contract::default()).is_err());
        let kept = std::fs::read_to_string(dir.path().join(SCHEMA_FILE)).unwrap();
        assert_eq!(kept, text);
    }
    // A folder in its place cannot be read either.
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(SCHEMA_FILE)).unwrap();
    assert!(read_contract(dir.path()).is_err());
}
