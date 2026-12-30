use super::*;

const EXAMPLE: &str = r#"format = "cdog/access"
version = 1
before = "0193a8f2-7c1e-7b40-9d3a-5f2c8e1b4a01"

[[requests]]
id = "0193a8f2-7c1e-7b40-9d3a-5f2c8e1b4a77"
name = "Orders/List"
expect = [
  { environment = "0193a8f2-7c1e-7b40-9d3a-5f2c8e1b4a02", name = "DEV/Customer", status = 200 },
  { environment = "0193a8f2-7c1e-7b40-9d3a-5f2c8e1b4a03", name = "DEV/Guest", status = 403 },
]
"#;

fn with_file(text: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(ACCESS_FILE), text).unwrap();
    dir
}

#[test]
fn writes_what_it_read() {
    let dir = with_file(EXAMPLE);
    let access = read_expected_access(dir.path()).unwrap();
    assert_eq!(access.requests[0].statuses[1].status, 403);
    write_expected_access(dir.path(), &access).unwrap();
    let written = std::fs::read_to_string(dir.path().join(ACCESS_FILE)).unwrap();
    assert_eq!(written, EXAMPLE);
}

#[test]
fn nothing_is_expected_without_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let access = read_expected_access(dir.path()).unwrap();
    assert!(access.is_empty() && access.before.is_none());
}

#[test]
fn a_damaged_or_newer_file_stays_as_it_is() {
    for (from, to) in [
        ("version = 1", "version = 99"),
        ("status = 403", "status = \"no\""),
        ("status = 403", "status = 70000"),
        ("before = \"0193", "before = \"x"),
        ("{ environment = \"0193", "{ environment = \"x"),
        ("\nid = \"0193", "\nid = \"x"),
        ("expect = [", "expect = [1,"),
    ] {
        let text = EXAMPLE.replacen(from, to, 1);
        assert_ne!(text, EXAMPLE);
        let dir = with_file(&text);
        assert!(read_expected_access(dir.path()).is_err(), "{to}");
        assert!(write_expected_access(dir.path(), &ExpectedAccess::default()).is_err());
        let kept = std::fs::read_to_string(dir.path().join(ACCESS_FILE)).unwrap();
        assert_eq!(kept, text);
    }
}
