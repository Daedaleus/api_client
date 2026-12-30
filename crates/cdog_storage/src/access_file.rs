//! `.access.toml` in the collection root: the status every request is
//! expected to answer with per role (`docs/format/v1.md`).

use std::path::Path;

use cdog_domain::access::{ExpectedAccess, ExpectedRequest, ExpectedStatus};
use cdog_domain::collection::ItemId;
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, value};

use crate::document;
use crate::error::StorageError;
use crate::format::{ACCESS_FILE, ACCESS_FORMAT, CURRENT_VERSION};

const BEFORE: &str = "before";
const REQUESTS: &str = "requests";
const ID: &str = "id";
const NAME: &str = "name";
const EXPECT: &str = "expect";
const ENVIRONMENT: &str = "environment";
const STATUS: &str = "status";

/// The expectations of the collection in `root`; none without a file.
///
/// # Errors
/// If the file is damaged, from a newer version or cannot be read.
pub fn read_expected_access(root: &Path) -> Result<ExpectedAccess, StorageError> {
    let path = root.join(ACCESS_FILE);
    if !path.exists() {
        return Ok(ExpectedAccess::default());
    }
    let parsed = document::read(&path, ACCESS_FORMAT)?;
    if parsed.read_only() {
        return Err(StorageError::ReadOnly {
            path,
            version: parsed.version,
        });
    }
    let before = match parsed.doc.get(BEFORE) {
        Some(item) => Some(uuid(item.as_str(), BEFORE, &path)?),
        None => None,
    };
    let requests = parsed
        .doc
        .get(REQUESTS)
        .and_then(Item::as_array_of_tables)
        .into_iter()
        .flatten()
        .map(|table| read_request(table, &path))
        .collect::<Result<_, _>>()?;
    Ok(ExpectedAccess { before, requests })
}

fn uuid(text: Option<&str>, field: &'static str, path: &Path) -> Result<ItemId, StorageError> {
    text.and_then(|id| id.parse().ok())
        .ok_or_else(|| StorageError::invalid(path, field, "must be a UUID"))
}

fn read_request(table: &Table, path: &Path) -> Result<ExpectedRequest, StorageError> {
    let statuses = table
        .get(EXPECT)
        .and_then(Item::as_array)
        .into_iter()
        .flatten()
        .map(|entry| {
            let entry = entry
                .as_inline_table()
                .ok_or_else(|| StorageError::invalid(path, EXPECT, "must hold tables"))?;
            let status = entry
                .get(STATUS)
                .and_then(toml_edit::Value::as_integer)
                .and_then(|status| u16::try_from(status).ok())
                .ok_or_else(|| StorageError::invalid(path, STATUS, "must be a status code"))?;
            let text = |key: &str| entry.get(key).and_then(toml_edit::Value::as_str);
            Ok(ExpectedStatus {
                environment: uuid(text(ENVIRONMENT), ENVIRONMENT, path)?,
                name: text(NAME).unwrap_or_default().to_owned(),
                status,
            })
        })
        .collect::<Result<_, StorageError>>()?;
    Ok(ExpectedRequest {
        id: uuid(table.get(ID).and_then(Item::as_str), ID, path)?,
        name: document::opt_str(table, NAME, path)?.unwrap_or_default(),
        statuses,
    })
}

/// Records the expectations of the collection in `root`.
///
/// # Errors
/// If a file that is there is damaged or from a newer version (left
/// untouched), or it cannot be written.
pub fn write_expected_access(root: &Path, access: &ExpectedAccess) -> Result<(), StorageError> {
    read_expected_access(root)?;
    let mut doc = DocumentMut::new();
    doc.insert("format", value(ACCESS_FORMAT));
    doc.insert("version", value(CURRENT_VERSION));
    if let Some(before) = access.before {
        doc.insert(BEFORE, value(before.to_string()));
    }
    let mut requests = ArrayOfTables::new();
    for request in &access.requests {
        let mut table = Table::new();
        table.insert(ID, value(request.id.to_string()));
        table.insert(NAME, value(&request.name));
        let mut statuses = Array::new();
        for expected in &request.statuses {
            let mut entry = InlineTable::new();
            entry.insert(ENVIRONMENT, expected.environment.to_string().into());
            entry.insert(NAME, expected.name.as_str().into());
            entry.insert(STATUS, i64::from(expected.status).into());
            statuses.push(entry);
        }
        // One role per line, so git shows what changed.
        for entry in statuses.iter_mut() {
            entry.decor_mut().set_prefix("\n  ");
        }
        statuses.set_trailing_comma(true);
        statuses.set_trailing("\n");
        table.insert(EXPECT, value(statuses));
        requests.push(table);
    }
    doc.insert(REQUESTS, Item::ArrayOfTables(requests));
    document::write_atomically(&root.join(ACCESS_FILE), doc.to_string())
}

#[cfg(test)]
#[path = "tests/access_file.rs"]
mod tests;
