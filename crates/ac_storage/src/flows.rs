//! Flow files: TypeScript tests in the collection's `flows` folder. They are
//! plain text without a header; their name is the flow's name.

use std::path::Path;

use ac_app::ports::FlowFile;

use crate::error::StorageError;
use crate::format::{EXTENSION, FLOW_SUFFIX, FLOWS_FOLDER, is_visible};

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
        let file = crate::names::file_name(&path);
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
