//! `.schema.json` in the collection root: the documented responses of an
//! imported description (`docs/format/v1.md`). JSON rather than TOML, as its
//! content is JSON schemas. Written by the app only, so it is replaced as a
//! whole.

use std::path::Path;

use cdog_app::ports::Contract;
use cdog_domain::product::is_format;
use serde_json::{Map, Value};

use crate::document;
use crate::error::StorageError;
use crate::format::{CURRENT_VERSION, SCHEMA_FILE, SCHEMA_FORMAT};

const FORMAT: &str = "format";
const VERSION: &str = "version";

/// The documented responses of the collection in `root`; `None` if there
/// are none.
///
/// # Errors
/// If the file is damaged, from a newer version or cannot be read.
pub fn read_contract(root: &Path) -> Result<Option<Contract>, StorageError> {
    let path = root.join(SCHEMA_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(StorageError::io(&path, error)),
    };
    let damaged = |message: String| StorageError::Json {
        path: path.clone(),
        message,
    };
    let json: Map<String, Value> =
        serde_json::from_str(&text).map_err(|error| damaged(error.to_string()))?;
    let found = json.get(FORMAT).and_then(Value::as_str);
    if !found.is_some_and(|found| is_format(found, SCHEMA_FORMAT)) {
        return Err(StorageError::WrongFormat {
            path,
            expected: SCHEMA_FORMAT,
            found: found.map(str::to_owned),
        });
    }
    let version = json
        .get(VERSION)
        .and_then(Value::as_i64)
        .filter(|version| *version >= 1)
        .ok_or_else(|| StorageError::invalid(&path, VERSION, "must be a whole number ≥ 1"))?;
    if version > CURRENT_VERSION {
        return Err(StorageError::ReadOnly { path, version });
    }
    let contract = Contract::from_json(&json).map_err(|error| damaged(error.to_string()))?;
    Ok(Some(contract))
}

/// Records the documented responses of the collection in `root`.
///
/// # Errors
/// If a file that is there is damaged or from a newer version (left
/// untouched), or it cannot be written.
pub fn write_contract(root: &Path, contract: &Contract) -> Result<(), StorageError> {
    read_contract(root)?;
    let path = root.join(SCHEMA_FILE);
    let mut json = Map::new();
    json.insert(FORMAT.into(), SCHEMA_FORMAT.into());
    json.insert(VERSION.into(), CURRENT_VERSION.into());
    json.extend(contract.to_json());
    let mut text = serde_json::to_string_pretty(&json).map_err(|error| StorageError::Json {
        path: path.clone(),
        message: error.to_string(),
    })?;
    text.push('\n');
    document::write_atomically(&path, text)
}

#[cfg(test)]
#[path = "tests/schema_file.rs"]
mod tests;
