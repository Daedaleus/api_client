use std::path::Path;

use super::*;

fn row(values: &[(&str, &str)]) -> DataRow {
    DataRow {
        values: values
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
    }
}

#[test]
fn the_format_comes_from_the_extension() {
    assert_eq!(
        DataFormat::of(Path::new("users.CSV")),
        Some(DataFormat::Csv)
    );
    assert_eq!(
        DataFormat::of(Path::new("a/users.json")),
        Some(DataFormat::Json)
    );
    assert_eq!(DataFormat::of(Path::new("users.txt")), None);
    assert_eq!(DataFormat::of(Path::new("users")), None);
}

#[test]
fn csv_rows_are_named_by_the_header() {
    let text = "\u{feff}user,password\r\nalice,s3cret\r\n\r\nbob,\"a, \"\"quoted\"\"\nvalue\"\n";
    assert_eq!(
        parse_data_file(DataFormat::Csv, text).unwrap(),
        [
            row(&[("user", "alice"), ("password", "s3cret")]),
            row(&[("user", "bob"), ("password", "a, \"quoted\"\nvalue")]),
        ]
    );
    // Without a closing line break, and with empty fields.
    assert_eq!(
        parse_data_file(DataFormat::Csv, "a,b\n,x").unwrap(),
        [row(&[("a", ""), ("b", "x")])]
    );
    assert_eq!(parse_data_file(DataFormat::Csv, "").unwrap(), []);
    assert_eq!(parse_data_file(DataFormat::Csv, "a,b\n").unwrap(), []);
}

#[test]
fn broken_csv_names_the_line() {
    assert_eq!(
        parse_data_file(DataFormat::Csv, "a,b\n1,2\n\"x\ny\",2,3\n"),
        Err(DataFileError::FieldCount {
            line: 3,
            expected: 2,
            found: 3
        })
    );
    assert_eq!(
        parse_data_file(DataFormat::Csv, "a\n1\n\"open\n"),
        Err(DataFileError::OpenQuote { line: 3 })
    );
}

#[test]
fn json_rows_keep_strings_and_write_other_values_as_json() {
    let text = r#"[{"user": "alice", "age": 31, "admin": true, "note": null, "tags": ["a"]}, {}]"#;
    assert_eq!(
        parse_data_file(DataFormat::Json, text).unwrap(),
        [
            row(&[
                ("user", "alice"),
                ("age", "31"),
                ("admin", "true"),
                ("note", ""),
                ("tags", "[\"a\"]"),
            ]),
            row(&[]),
        ]
    );
}

#[test]
fn json_that_is_not_rows_is_refused() {
    assert!(matches!(
        parse_data_file(DataFormat::Json, "[1"),
        Err(DataFileError::Json(_))
    ));
    assert_eq!(
        parse_data_file(DataFormat::Json, r#"{"a": 1}"#),
        Err(DataFileError::NotRows)
    );
    assert_eq!(
        parse_data_file(DataFormat::Json, "[1]"),
        Err(DataFileError::NotRows)
    );
}
