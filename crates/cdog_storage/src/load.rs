//! Reads a collection folder into the domain tree.
//!
//! Tolerant by design: a damaged file is reported as a [`LoadProblem`] and
//! skipped, the rest of the collection still opens. Nothing is written.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use cdog_app::ports::FlowFile;
use cdog_app::ports::PROTOS_FOLDER;
use cdog_domain::collection::{Collection, Folder, Item, ItemId};
use cdog_domain::environment::Environment;

use crate::document;
use crate::environment_file::read_environment;
use crate::error::{LoadProblem, StorageError};
use crate::format::{
    COLLECTION_FILE, COLLECTION_FORMAT, ENVIRONMENTS_FOLDER, EXTENSION, FLOWS_FOLDER, FOLDER_FILE,
    FOLDER_FORMAT, RESERVED_ROOT_FOLDERS, is_visible,
};
use crate::names::file_stem;
use crate::request_file::read_request;
use crate::{auth, docs, scripts, tls, transport, variables};

/// A loaded collection with the file behind every item.
#[derive(Debug)]
pub struct LoadedCollection {
    /// The collection folder.
    pub root: PathBuf,
    /// The request tree.
    pub collection: Collection,
    /// Environments, sorted by name.
    pub environments: Vec<Environment>,
    /// Flows, sorted by name.
    pub flows: Vec<FlowFile>,
    /// Where each item (collection, folder, request, environment) lives.
    pub entries: HashMap<ItemId, Entry>,
    /// Files and folders that could not be loaded.
    pub problems: Vec<LoadProblem>,
}

/// Where an item lives on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The collection or folder directory, or the request file.
    pub path: PathBuf,
    /// What it is.
    pub kind: EntryKind,
    /// Written by a newer version or settings damaged: never written.
    pub read_only: bool,
}

/// Kind of an [`Entry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// The collection root.
    Collection,
    /// A folder of the collection.
    Folder,
    /// A request file.
    Request,
    /// An environment file.
    Environment,
}

/// Loads the collection in `root`.
///
/// # Errors
/// Only if the collection itself cannot be opened (`collection.toml`
/// missing, damaged or of another format); problems with single files are
/// listed in [`LoadedCollection::problems`].
pub fn load_collection(root: &Path) -> Result<LoadedCollection, StorageError> {
    let settings = root.join(COLLECTION_FILE);
    if !settings.is_file() {
        return Err(StorageError::NotACollection {
            path: root.to_owned(),
        });
    }
    let parsed = document::read(&settings, COLLECTION_FORMAT)?;
    let table = parsed.doc.as_table();
    let id = document::id(table, &settings, root)?;
    let name = document::opt_str(table, "name", &settings)?.unwrap_or_else(|| file_stem(root));
    let order = document::order(table, &settings)?;
    let variables = variables::read(table.get(variables::KEY), &settings, variables::KEY)?;
    let auth = auth::read(table.get(auth::KEY), &settings, auth::KEY)?;
    let certificate_check = tls::read(table, &settings)?;
    let transport = transport::read(table, &settings)?;
    let scripts = scripts::read(table.get(scripts::KEY), &settings, scripts::KEY)?;
    let docs = docs::read(table, &settings)?;

    let mut loader = Loader::default();
    loader.entries.insert(
        id,
        Entry {
            path: root.to_owned(),
            kind: EntryKind::Collection,
            read_only: parsed.read_only(),
        },
    );
    let items = loader.items(root, &order, true);
    let environments = loader.environments(&root.join(ENVIRONMENTS_FOLDER));
    let flows = crate::flows::list_flows(root).unwrap_or_else(|error| {
        loader.problem(error);
        Vec::new()
    });
    Ok(LoadedCollection {
        root: root.to_owned(),
        collection: Collection {
            transport,
            scripts,
            id,
            name,
            items,
            variables,
            auth,
            certificate_check,
            docs,
        },
        environments,
        flows,
        entries: loader.entries,
        problems: loader.problems,
    })
}

/// What a `folder.toml` holds.
struct FolderSettings {
    id: ItemId,
    name: String,
    order: Vec<String>,
    variables: Vec<cdog_domain::environment::Variable>,
    auth: cdog_domain::auth::Auth,
    certificate_check: cdog_domain::tls::CertificateCheck,
    transport: cdog_domain::transport::TransportSettings,
    scripts: cdog_domain::script::Scripts,
    docs: String,
    read_only: bool,
}

#[derive(Default)]
struct Loader {
    entries: HashMap<ItemId, Entry>,
    problems: Vec<LoadProblem>,
}

impl Loader {
    fn problem(&mut self, error: StorageError) {
        self.problems.push(LoadProblem { error });
    }

    /// The items of `dir`: listed in `order` first, the rest by name.
    fn items(&mut self, dir: &Path, order: &[String], is_root: bool) -> Vec<Item> {
        let names = match Self::names(dir, is_root) {
            Ok(names) => names,
            Err(error) => {
                self.problem(error);
                return Vec::new();
            }
        };
        let mut ordered: Vec<&String> = Vec::with_capacity(names.len());
        for listed in order {
            if let Some(name) = names.iter().find(|name| *name == listed)
                && !ordered.contains(&name)
            {
                ordered.push(name);
            }
        }
        for name in &names {
            if !ordered.contains(&name) {
                ordered.push(name);
            }
        }
        ordered
            .into_iter()
            .filter_map(|name| {
                let path = dir.join(name);
                if path.is_dir() {
                    Some(self.folder(&path))
                } else {
                    self.request(&path)
                }
            })
            .collect()
    }

    /// Names of folders and request files in `dir`, sorted case-insensitively.
    fn names(dir: &Path, is_root: bool) -> Result<Vec<String>, StorageError> {
        entry_names(dir, is_root)
    }

    fn folder(&mut self, dir: &Path) -> Item {
        let settings = dir.join(FOLDER_FILE);
        let defaults = || FolderSettings {
            id: document::derived_id(dir),
            name: file_stem(dir),
            order: Vec::new(),
            variables: Vec::new(),
            auth: cdog_domain::auth::Auth::Inherit,
            certificate_check: cdog_domain::tls::CertificateCheck::Inherit,
            transport: cdog_domain::transport::TransportSettings::default(),
            scripts: cdog_domain::script::Scripts::default(),
            docs: String::new(),
            read_only: false,
        };
        let FolderSettings {
            id,
            name,
            order,
            variables,
            auth,
            certificate_check,
            transport,
            scripts,
            docs,
            read_only,
        } = if settings.is_file() {
            match Self::folder_settings(&settings) {
                Ok(values) => values,
                Err(error) => {
                    // Show the contents anyway, but never overwrite the
                    // damaged settings.
                    self.problem(error);
                    FolderSettings {
                        read_only: true,
                        ..defaults()
                    }
                }
            }
        } else {
            defaults()
        };
        let id = self.unique(id, dir);
        let items = self.items(dir, &order, false);
        self.entries.insert(
            id,
            Entry {
                path: dir.to_owned(),
                kind: EntryKind::Folder,
                read_only,
            },
        );
        Item::Folder(Folder {
            transport,
            scripts,
            id,
            name,
            items,
            variables,
            auth,
            certificate_check,
            docs,
        })
    }

    fn folder_settings(settings: &Path) -> Result<FolderSettings, StorageError> {
        let parsed = document::read(settings, FOLDER_FORMAT)?;
        let table = parsed.doc.as_table();
        let dir = settings.parent().unwrap_or(settings);
        Ok(FolderSettings {
            id: document::id(table, settings, dir)?,
            name: document::opt_str(table, "name", settings)?.unwrap_or_else(|| file_stem(dir)),
            order: document::order(table, settings)?,
            variables: variables::read(table.get(variables::KEY), settings, variables::KEY)?,
            auth: auth::read(table.get(auth::KEY), settings, auth::KEY)?,
            certificate_check: tls::read(table, settings)?,
            transport: transport::read(table, settings)?,
            scripts: scripts::read(table.get(scripts::KEY), settings, scripts::KEY)?,
            docs: docs::read(table, settings)?,
            read_only: parsed.read_only(),
        })
    }

    /// The environment files in `dir` (missing folder = none), by name.
    fn environments(&mut self, dir: &Path) -> Vec<Environment> {
        if !dir.is_dir() {
            return Vec::new();
        }
        let names = match Self::names(dir, false) {
            Ok(names) => names,
            Err(error) => {
                self.problem(error);
                return Vec::new();
            }
        };
        let mut environments = Vec::new();
        for name in names {
            let path = dir.join(name);
            if path.is_dir() {
                continue;
            }
            match read_environment(&path) {
                Ok((mut environment, read_only)) => {
                    environment.id = self.unique(environment.id, &path);
                    self.entries.insert(
                        environment.id,
                        Entry {
                            path,
                            kind: EntryKind::Environment,
                            read_only,
                        },
                    );
                    environments.push(environment);
                }
                Err(error) => self.problem(error),
            }
        }
        environments
    }

    fn request(&mut self, path: &Path) -> Option<Item> {
        match read_request(path) {
            Ok((mut request, read_only)) => {
                request.id = self.unique(request.id, path);
                // Damaged examples are reported; the request still opens.
                match crate::examples_file::read(path) {
                    Ok(examples) => request.examples = examples,
                    Err(error) => self.problem(error),
                }
                self.entries.insert(
                    request.id,
                    Entry {
                        path: path.to_owned(),
                        kind: EntryKind::Request,
                        read_only,
                    },
                );
                Some(Item::Request(request))
            }
            Err(error) => {
                self.problem(error);
                None
            }
        }
    }

    /// A copied file brings the id of its original; it gets one derived from
    /// its own path (stable across loads, written on its next save) so every
    /// item stays addressable.
    fn unique(&self, id: ItemId, item: &Path) -> ItemId {
        if self.entries.contains_key(&id) {
            document::derived_id(item)
        } else {
            id
        }
    }
}

/// Names of folders and request files in `dir`, sorted case-insensitively
/// (the collection folder leaves out its reserved folders).
pub(crate) fn entry_names(dir: &Path, is_root: bool) -> Result<Vec<String>, StorageError> {
    let reading = std::fs::read_dir(dir).map_err(|error| StorageError::io(dir, error))?;
    let mut names = Vec::new();
    for entry in reading {
        let entry = entry.map_err(|error| StorageError::io(dir, error))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let settings = if is_root {
            COLLECTION_FILE
        } else {
            FOLDER_FILE
        };
        let wanted = if path.is_dir() {
            let reserved = is_root && RESERVED_ROOT_FOLDERS.contains(&name.as_str());
            !reserved
                || (name == FLOWS_FOLDER && crate::flows::holds_requests(&path))
                || (name == PROTOS_FOLDER && holds_toml(&path))
        } else {
            name != settings
                && !crate::examples_file::is_examples_file(&name)
                && !(is_root && crate::project_file::is_project(&path))
                && path
                    .extension()
                    .is_some_and(|extension| extension == EXTENSION)
        };
        if wanted && is_visible(&name) {
            names.push(name);
        }
    }
    names.sort_by_key(|name| name.to_lowercase());
    Ok(names)
}

/// Whether there is a collection file anywhere below `dir`: then it is a
/// request folder that happens to be named `protos`.
fn holds_toml(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let path = entry.path();
            if path.is_dir() {
                holds_toml(&path)
            } else {
                path.extension()
                    .is_some_and(|extension| extension == EXTENSION)
            }
        })
    })
}

#[cfg(test)]
#[path = "tests/load.rs"]
mod tests;
