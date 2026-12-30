//! Projects: files that group collections.

use std::path::PathBuf;

use cdog_domain::collection::ItemId;

/// A project as it is on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedProject {
    /// The folder with the project file.
    pub root: PathBuf,
    /// Identity of the project.
    pub id: ItemId,
    /// Display name.
    pub name: String,
    /// The folders of its collections (they may be missing on this machine).
    pub collections: Vec<PathBuf>,
    /// Written by a newer program version.
    pub read_only: bool,
}

/// One change to a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectChange {
    /// Give it another name.
    Rename(String),
    /// Add the collection in this folder.
    Add(PathBuf),
    /// Remove the collection in this folder; its files stay.
    Remove(PathBuf),
}
