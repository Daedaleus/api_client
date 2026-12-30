//! `project.toml`: a project groups collections (`docs/format/project-v1.md`).
//!
//! Its collections are written as paths relative to the file, with `/` on
//! every platform, so the file works for everyone who has the same folders.

use std::path::{Component, Path, PathBuf};

use cdog_app::ports::{OpenedProject, ProjectChange};
use cdog_domain::collection::ItemId;
use toml_edit::{Array, DocumentMut, Item, Value, value};

use crate::document;
use crate::error::StorageError;
use crate::format::{CURRENT_VERSION, PROJECT_FILE, PROJECT_FORMAT};

const ID: &str = "id";
const NAME: &str = "name";
const COLLECTIONS: &str = "collections";

/// Reads the project in the folder `root`.
///
/// # Errors
/// [`StorageError::NotAProject`] without a `project.toml`, or the file is
/// damaged.
pub fn load_project(root: &Path) -> Result<OpenedProject, StorageError> {
    let path = root.join(PROJECT_FILE);
    if !path.is_file() {
        return Err(StorageError::NotAProject {
            path: root.to_owned(),
        });
    }
    let parsed = document::read(&path, PROJECT_FORMAT)?;
    let id = document::opt_str(parsed.doc.as_table(), ID, &path)?
        .and_then(|id| id.parse().ok())
        .ok_or_else(|| StorageError::invalid(&path, ID, "must be a UUID"))?;
    let name = document::opt_str(parsed.doc.as_table(), NAME, &path)?
        .ok_or_else(|| StorageError::invalid(&path, NAME, "missing"))?;
    let mut collections = Vec::new();
    for entry in &listed(&parsed.doc, &path)? {
        let entry = entry
            .as_str()
            .ok_or_else(|| StorageError::invalid(&path, COLLECTIONS, "must be texts"))?;
        let collection = resolve(root, entry);
        if !collections.contains(&collection) {
            collections.push(collection);
        }
    }
    Ok(OpenedProject {
        root: root.to_owned(),
        id,
        name,
        collections,
        read_only: parsed.read_only(),
    })
}

/// Creates an empty project in the folder `root` (made if needed).
///
/// # Errors
/// [`StorageError::ProjectExists`] if there is one, or the file cannot be
/// written.
pub fn create_project(root: &Path, name: &str) -> Result<OpenedProject, StorageError> {
    let path = root.join(PROJECT_FILE);
    if path.exists() {
        return Err(StorageError::ProjectExists {
            path: root.to_owned(),
        });
    }
    std::fs::create_dir_all(root).map_err(|error| StorageError::io(root, error))?;
    let mut doc = DocumentMut::new();
    doc.insert("format", value(PROJECT_FORMAT));
    doc.insert("version", value(CURRENT_VERSION));
    doc.insert(ID, value(ItemId::new().to_string()));
    doc.insert(NAME, value(name));
    doc.insert(COLLECTIONS, value(Array::new()));
    document::write_atomically(&path, doc.to_string())?;
    load_project(root)
}

/// Applies `change` to the project as it is on disk now, so entries others
/// added meanwhile stay.
///
/// # Errors
/// If the project cannot be read, comes from a newer version, cannot be
/// written, or an added collection has no path relative to it.
pub fn change_project(root: &Path, change: &ProjectChange) -> Result<OpenedProject, StorageError> {
    let project = load_project(root)?;
    let path = root.join(PROJECT_FILE);
    let mut parsed = document::read(&path, PROJECT_FORMAT)?;
    if parsed.read_only() {
        return Err(StorageError::ReadOnly {
            path,
            version: parsed.version,
        });
    }
    match change {
        ProjectChange::Rename(name) => {
            document::set(parsed.doc.as_table_mut(), NAME, name.as_str());
        }
        ProjectChange::Add(collection) => {
            let collection = clean(collection);
            if project.collections.contains(&collection) {
                return Ok(project);
            }
            let entry = relative(root, &collection)
                .ok_or(StorageError::NoRelativePath { path: collection })?;
            let mut list = listed(&parsed.doc, &path)?;
            // One per line: additions of several people merge well in git.
            let mut entry = Value::from(entry);
            entry.decor_mut().set_prefix("\n    ");
            list.push_formatted(entry);
            list.set_trailing_comma(true);
            list.set_trailing("\n");
            parsed.doc.insert(COLLECTIONS, value(list));
        }
        ProjectChange::Remove(collection) => {
            let collection = clean(collection);
            let mut list = listed(&parsed.doc, &path)?;
            list.retain(|entry| {
                entry
                    .as_str()
                    .is_none_or(|entry| resolve(root, entry) != collection)
            });
            if list.is_empty() {
                list = Array::new();
            }
            parsed.doc.insert(COLLECTIONS, value(list));
        }
    }
    document::write_atomically(&path, parsed.doc.to_string())?;
    load_project(root)
}

/// Whether the file is a project. A request can be called `project.toml` too,
/// so the name alone does not tell.
pub(crate) fn is_project(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == PROJECT_FILE)
        && document::read(path, PROJECT_FORMAT).is_ok()
}

/// The list of collections; missing means none.
fn listed(doc: &DocumentMut, path: &Path) -> Result<Array, StorageError> {
    match doc.get(COLLECTIONS) {
        None => Ok(Array::new()),
        Some(Item::Value(Value::Array(list))) => Ok(list.clone()),
        Some(_) => Err(StorageError::invalid(path, COLLECTIONS, "must be a list")),
    }
}

/// The folder an entry of the list means.
fn resolve(root: &Path, entry: &str) -> PathBuf {
    clean(&root.join(entry))
}

/// `path` without `.` and `..`, with the platform's separators: the same
/// folder always has the same path, whichever way it was reached.
fn clean(path: &Path) -> PathBuf {
    let mut cleaned = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir if cleaned.file_name().is_some() => {
                cleaned.pop();
            }
            other => cleaned.push(other),
        }
    }
    cleaned
}

/// The way from the folder `root` to `target`; `None` between two drives.
fn relative(root: &Path, target: &Path) -> Option<String> {
    let root = clean(root);
    let (from, to): (Vec<_>, Vec<_>) = (root.components().collect(), target.components().collect());
    let shared = from.iter().zip(&to).take_while(|(a, b)| same(a, b)).count();
    if shared == 0 {
        return None;
    }
    let up = std::iter::repeat_n("..".to_owned(), from.len() - shared);
    let down = to[shared..]
        .iter()
        .map(|component| component.as_os_str().to_string_lossy().into_owned());
    let steps: Vec<_> = up.chain(down).collect();
    Some(if steps.is_empty() {
        ".".to_owned()
    } else {
        steps.join("/")
    })
}

/// Windows does not tell upper from lower case in paths.
fn same(a: &Component<'_>, b: &Component<'_>) -> bool {
    a == b || (cfg!(windows) && a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
}

#[cfg(test)]
#[path = "tests/project_file.rs"]
mod tests;
