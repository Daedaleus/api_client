//! `.source.toml` in the collection root: what the collection was imported
//! from (`docs/format/v1.md`). Written by the app only, so it is replaced as
//! a whole.

use std::path::Path;

use cdog_domain::source::{Fingerprints, ImportSource, SourceField, SourceRequest};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, value};

use crate::document;
use crate::error::StorageError;
use crate::format::{CURRENT_VERSION, SOURCE_FILE, SOURCE_FORMAT};

const URL: &str = "url";
const REQUESTS: &str = "requests";
const KEY: &str = "key";
const ID: &str = "id";

/// The source of the collection in `root`; `None` if none is recorded.
///
/// # Errors
/// If the file is damaged, from a newer version or cannot be read.
pub fn read_import_source(root: &Path) -> Result<Option<ImportSource>, StorageError> {
    let path = root.join(SOURCE_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let parsed = document::read(&path, SOURCE_FORMAT)?;
    if parsed.read_only() {
        return Err(StorageError::ReadOnly {
            path,
            version: parsed.version,
        });
    }
    let requests = parsed
        .doc
        .get(REQUESTS)
        .and_then(Item::as_array_of_tables)
        .into_iter()
        .flatten()
        .map(|table| read_request(table, &path))
        .collect::<Result<_, _>>()?;
    Ok(Some(ImportSource {
        url: document::opt_str(parsed.doc.as_table(), URL, &path)?,
        requests,
    }))
}

fn read_request(table: &Table, path: &Path) -> Result<SourceRequest, StorageError> {
    let text = |key: &str| table.get(key).and_then(Item::as_str);
    let key = text(KEY).ok_or_else(|| StorageError::invalid(path, KEY, "missing"))?;
    let id = text(ID)
        .and_then(|id| id.parse().ok())
        .ok_or_else(|| StorageError::invalid(path, ID, "must be a UUID"))?;
    Ok(SourceRequest {
        key: key.to_owned(),
        id,
        // A missing one counts as changed by the user: nothing gets lost.
        fingerprints: Fingerprints::new(|field| {
            text(field.as_str()).unwrap_or_default().to_owned()
        }),
    })
}

/// Records the source of the collection in `root`.
///
/// # Errors
/// If a file that is there is damaged or from a newer version (left
/// untouched), or it cannot be written.
pub fn write_import_source(root: &Path, source: &ImportSource) -> Result<(), StorageError> {
    read_import_source(root)?;
    let mut doc = DocumentMut::new();
    doc.insert("format", value(SOURCE_FORMAT));
    doc.insert("version", value(CURRENT_VERSION));
    if let Some(url) = &source.url {
        doc.insert(URL, value(url));
    }
    let mut requests = ArrayOfTables::new();
    for request in &source.requests {
        let mut table = Table::new();
        table.insert(KEY, value(&request.key));
        table.insert(ID, value(request.id.to_string()));
        for field in SourceField::ALL {
            table.insert(field.as_str(), value(request.fingerprints.get(field)));
        }
        requests.push(table);
    }
    doc.insert(REQUESTS, Item::ArrayOfTables(requests));
    document::write_atomically(&root.join(SOURCE_FILE), doc.to_string())
}

#[cfg(test)]
#[path = "tests/import_source_file.rs"]
mod tests;
