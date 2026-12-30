//! Flow files: TypeScript tests in the collection's `flows` folder. They are
//! plain text without a header; their name is the flow's name.

use std::path::Path;

use cdog_app::ports::FlowFile;

use crate::error::StorageError;
use crate::format::{EXTENSION, FLOW_SUFFIX, FLOWS_FOLDER, is_visible};
use crate::names::{file_name, slug, unique_flow};

/// File name of a flow whose name has no usable character.
const FALLBACK: &str = "flow";

/// The flows of the collection in `root`, by name (missing folder = none).
///
/// # Errors
/// If the folder cannot be read.
pub fn list_flows(root: &Path) -> Result<Vec<FlowFile>, StorageError> {
    let dir = root.join(FLOWS_FOLDER);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut flows = Vec::new();
    let reading = std::fs::read_dir(&dir).map_err(|error| StorageError::io(&dir, error))?;
    for entry in reading {
        let path = entry.map_err(|error| StorageError::io(&dir, error))?.path();
        let file = file_name(&path);
        if let Some(name) = file.strip_suffix(FLOW_SUFFIX)
            && !name.is_empty()
            && is_visible(&file)
            && path.is_file()
        {
            flows.push(FlowFile {
                name: name.to_owned(),
                path,
            });
        }
    }
    flows.sort_by_key(|flow| flow.name.to_lowercase());
    Ok(flows)
}

/// Creates a flow named after `name` in the collection at `root`; its name
/// follows from the file name.
///
/// # Errors
/// If the file cannot be written.
pub fn create_flow(root: &Path, name: &str, source: &str) -> Result<String, StorageError> {
    let dir = root.join(FLOWS_FOLDER);
    std::fs::create_dir_all(&dir).map_err(|error| StorageError::io(&dir, error))?;
    let path = unique_flow(&dir, &slug(name, FALLBACK));
    std::fs::write(&path, source).map_err(|error| StorageError::io(&path, error))?;
    let file = file_name(&path);
    Ok(file.strip_suffix(FLOW_SUFFIX).unwrap_or(&file).to_owned())
}

/// Whether the folder `flows` at `dir` is one with requests, as collections
/// from before flows may have: then it stays in the request tree.
pub(crate) fn holds_requests(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let path = entry.path();
            path.is_dir()
                || path
                    .extension()
                    .is_some_and(|extension| extension == EXTENSION)
        })
    })
}

#[cfg(test)]
#[path = "tests/flows.rs"]
mod tests;
