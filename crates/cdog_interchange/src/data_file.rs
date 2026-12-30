//! Data files of a run: one row of variables per iteration, as Postman's
//! and Bruno's runners read them.
//!
//! - CSV: the first line names the variables, every further line is a row
//!   (RFC 4180: fields in double quotes may hold commas, line breaks and
//!   doubled quotes; empty lines are skipped).
//! - JSON: an array of objects; strings are taken as they are, other values
//!   as their JSON text (`null` as empty).

use std::path::Path;

use thiserror::Error;

/// The variables of one iteration, in the order of the file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DataRow {
    /// Name and value of each variable.
    pub values: Vec<(String, String)>,
}

/// The formats a data file can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataFormat {
    /// Comma-separated values with a header line.
    Csv,
    /// An array of objects.
    Json,
}

impl DataFormat {
    /// The format named by a file's extension (`.csv`, `.json`), if any.
    #[must_use]
    pub fn of(file: &Path) -> Option<Self> {
        let extension = file.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "csv" => Some(Self::Csv),
            "json" => Some(Self::Json),
            _ => None,
        }
    }
}

/// Why a data file could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DataFileError {
    /// A CSV line has more or fewer fields than the header.
    #[error("line {line} has {found} fields, the header has {expected}")]
    FieldCount {
        /// 1-based line where the row starts.
        line: usize,
        /// Fields in the header.
        expected: usize,
        /// Fields in the row.
        found: usize,
    },
    /// A quoted CSV field is not closed.
    #[error("a quoted field starting on line {line} is not closed")]
    OpenQuote {
        /// 1-based line where the field starts.
        line: usize,
    },
    /// The file is not valid JSON.
    #[error("not valid JSON: {0}")]
    Json(String),
    /// The JSON is not an array of objects.
    #[error("not an array of objects")]
    NotRows,
}

/// The rows of a data file in `format`.
///
/// # Errors
/// If the text does not have the format's shape (see [`DataFileError`]).
pub fn parse_data_file(format: DataFormat, text: &str) -> Result<Vec<DataRow>, DataFileError> {
    match format {
        DataFormat::Csv => parse_csv(text),
        DataFormat::Json => parse_json(text),
    }
}

fn parse_json(text: &str) -> Result<Vec<DataRow>, DataFileError> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| DataFileError::Json(error.to_string()))?;
    let serde_json::Value::Array(rows) = value else {
        return Err(DataFileError::NotRows);
    };
    rows.into_iter()
        .map(|row| match row {
            serde_json::Value::Object(fields) => Ok(DataRow {
                values: fields
                    .into_iter()
                    .map(|(name, value)| (name, json_text(value)))
                    .collect(),
            }),
            _ => Err(DataFileError::NotRows),
        })
        .collect()
}

fn json_text(value: serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text,
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}

const QUOTE: char = '"';
const SEPARATOR: char = ',';

fn parse_csv(text: &str) -> Result<Vec<DataRow>, DataFileError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut records = csv_records(text)?.into_iter();
    let Some((_, header)) = records.next() else {
        return Ok(Vec::new());
    };
    records
        .map(|(line, fields)| {
            if fields.len() != header.len() {
                return Err(DataFileError::FieldCount {
                    line,
                    expected: header.len(),
                    found: fields.len(),
                });
            }
            Ok(DataRow {
                values: header.iter().cloned().zip(fields).collect(),
            })
        })
        .collect()
}

/// The non-empty records of a CSV text, each with the line it starts on.
fn csv_records(text: &str) -> Result<Vec<(usize, Vec<String>)>, DataFileError> {
    let mut records = Vec::new();
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut line = 1;
    let mut start = 1;
    let mut quoted_since = None;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted_since.is_some() {
            match c {
                QUOTE if chars.peek() == Some(&QUOTE) => {
                    chars.next();
                    field.push(QUOTE);
                }
                QUOTE => quoted_since = None,
                '\n' => {
                    line += 1;
                    field.push(c);
                }
                _ => field.push(c),
            }
            continue;
        }
        match c {
            QUOTE if field.is_empty() => quoted_since = Some(line),
            SEPARATOR => fields.push(std::mem::take(&mut field)),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                fields.push(std::mem::take(&mut field));
                push_record(&mut records, start, std::mem::take(&mut fields));
                line += 1;
                start = line;
            }
            _ => field.push(c),
        }
    }
    if let Some(line) = quoted_since {
        return Err(DataFileError::OpenQuote { line });
    }
    fields.push(field);
    push_record(&mut records, start, fields);
    Ok(records)
}

/// Keeps a record unless it is an empty line.
fn push_record(records: &mut Vec<(usize, Vec<String>)>, line: usize, fields: Vec<String>) {
    if !(fields.len() == 1 && fields[0].is_empty()) {
        records.push((line, fields));
    }
}

#[cfg(test)]
#[path = "tests/data_file.rs"]
mod tests;
