//! A project as the UI shows it.

use serde::Serialize;

use crate::ports::OpenedProject;

/// A project: a name and the collections that belong together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    /// The folder with the project file; identifies the project in commands.
    pub root: String,
    /// Display name.
    pub name: String,
    /// The folders of its collections, in the order of the file.
    pub collections: Vec<String>,
    /// From a newer program version: it can be used but not changed.
    pub read_only: bool,
}

impl From<&OpenedProject> for ProjectView {
    fn from(project: &OpenedProject) -> Self {
        Self {
            root: project.root.display().to_string(),
            name: project.name.clone(),
            collections: project
                .collections
                .iter()
                .map(|root| root.display().to_string())
                .collect(),
            read_only: project.read_only,
        }
    }
}
