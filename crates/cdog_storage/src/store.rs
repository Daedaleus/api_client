//! The [`CollectionStore`] port of `cdog_app`, implemented on the files of
//! this crate.

use std::path::{Path, PathBuf};

use cdog_app::ports::{
    CollectionStore, Contract, Location, OpenedCollection, OpenedProject, ProjectChange, SecretsOf,
    StoreError, StoreErrorKind, TextFile,
};
use cdog_domain::access::ExpectedAccess;
use cdog_domain::collection::{Collection, ItemId, Request, RequestDefaults};
use cdog_domain::environment::Environment;
use cdog_domain::example::ResponseExample;
use cdog_domain::source::ImportSource;

use crate::error::StorageError;
use crate::format::ENVIRONMENTS_FOLDER;
use crate::load::{LoadedCollection, load_collection};
use crate::{
    arrange, create, environment_file, project_file, remove, request_file, secrets_file, settings,
    temporary,
};

/// How removed items are discarded.
pub type Discard = fn(&Path) -> std::io::Result<()>;

/// Collections as folders of TOML files.
#[derive(Debug, Clone)]
pub struct FileStore {
    discard: Discard,
    /// Where unsaved collections live (see `temporary`).
    temporary_base: PathBuf,
}

impl Default for FileStore {
    fn default() -> Self {
        Self {
            discard: move_to_trash,
            temporary_base: std::env::temp_dir(),
        }
    }
}

impl FileStore {
    /// A store that moves removed items to the system trash.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A store that discards removed items with `discard` instead (tests
    /// must not touch the real trash).
    #[must_use]
    pub fn with_discard(discard: Discard) -> Self {
        Self {
            discard,
            ..Self::default()
        }
    }

    /// The same store with unsaved collections below `base` instead of the
    /// system's temp folder (tests).
    #[must_use]
    pub fn with_temporary_base(mut self, base: impl Into<PathBuf>) -> Self {
        self.temporary_base = base.into();
        self
    }
}

/// The system trash (recycle bin); nothing is deleted for good.
fn move_to_trash(path: &Path) -> std::io::Result<()> {
    trash::delete(path).map_err(|error| std::io::Error::other(error.to_string()))
}

impl CollectionStore for FileStore {
    fn open(&self, root: &Path) -> Result<OpenedCollection, StoreError> {
        load_collection(root).map(opened).map_err(store_error)
    }

    fn create_collection(&self, root: &Path, name: &str) -> Result<OpenedCollection, StoreError> {
        create::create_collection(root, name)
            .map(opened)
            .map_err(store_error)
    }

    fn save_request(&self, file: &Path, request: &Request) -> Result<(), StoreError> {
        request_file::save_request(file, request).map_err(store_error)
    }

    fn save_examples(&self, file: &Path, examples: &[ResponseExample]) -> Result<(), StoreError> {
        crate::examples_file::write(file, examples).map_err(store_error)
    }

    fn create_request(&self, dir: &Path, request: &Request) -> Result<PathBuf, StoreError> {
        create::create_request(dir, request).map_err(store_error)
    }

    fn create_folder(&self, parent: &Path, name: &str) -> Result<(PathBuf, ItemId), StoreError> {
        create::create_folder(parent, name).map_err(store_error)
    }

    fn move_item(&self, path: &Path, to_dir: &Path, position: usize) -> Result<(), StoreError> {
        arrange::move_item(path, to_dir, position)
            .map(|_| ())
            .map_err(store_error)
    }

    fn rename_collection(&self, root: &Path, name: &str) -> Result<(), StoreError> {
        settings::rename_collection(root, name).map_err(store_error)
    }

    fn rename_folder(&self, dir: &Path, id: ItemId, name: &str) -> Result<(), StoreError> {
        settings::save_folder_settings(dir, id, name).map_err(store_error)
    }

    /// An environment's secrets go to the trash with it.
    fn remove(&self, path: &Path) -> Result<(), StoreError> {
        remove::remove_item(path, self.discard).map_err(store_error)?;
        if is_environment_file(path) {
            self.discard_secrets(SecretsOf::Environment(path))?;
        }
        Ok(())
    }

    fn save_environment(&self, file: &Path, environment: &Environment) -> Result<(), StoreError> {
        environment_file::save_environment(file, environment).map_err(store_error)
    }

    fn create_environment(&self, root: &Path, environment: &Environment) -> Result<(), StoreError> {
        environment_file::create_environment(root, environment)
            .map(|_| ())
            .map_err(store_error)
    }

    fn save_collection_defaults(
        &self,
        root: &Path,
        defaults: &RequestDefaults,
    ) -> Result<(), StoreError> {
        settings::save_collection_defaults(root, defaults).map_err(store_error)
    }

    fn save_folder_defaults(
        &self,
        dir: &Path,
        id: ItemId,
        name: &str,
        defaults: &RequestDefaults,
    ) -> Result<(), StoreError> {
        settings::save_folder_defaults(dir, id, name, defaults).map_err(store_error)
    }

    fn import_collection(
        &self,
        root: &Path,
        collection: &Collection,
        environments: &[Environment],
    ) -> Result<OpenedCollection, StoreError> {
        create::write_collection(root, collection, environments)
            .map(opened)
            .map_err(store_error)
    }

    fn read_tree(&self, dir: &Path, extensions: &[&str]) -> Result<Vec<TextFile>, StoreError> {
        let mut files = Vec::new();
        crate::tree::read_tree(dir, dir, extensions, &mut files).map_err(store_error)?;
        Ok(files)
    }

    fn create_flow(&self, root: &Path, name: &str, source: &str) -> Result<String, StoreError> {
        crate::flows::create_flow(root, name, source).map_err(store_error)
    }

    fn read_text(&self, file: &Path) -> Result<String, StoreError> {
        std::fs::read_to_string(file)
            .map_err(|error| store_error(crate::error::StorageError::io(file, error)))
    }

    fn write_file(&self, file: &Path, bytes: &[u8]) -> Result<(), StoreError> {
        crate::document::write_atomically(file, bytes).map_err(store_error)
    }

    fn write_new_file(&self, file: &Path, bytes: &[u8]) -> Result<bool, StoreError> {
        use std::io::Write as _;
        let opened = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(file);
        let io = |error| store_error(crate::error::StorageError::io(file, error));
        match opened {
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
            Err(error) => Err(io(error)),
            Ok(mut handle) => handle.write_all(bytes).map(|()| true).map_err(io),
        }
    }

    fn read_secrets(&self, of: SecretsOf<'_>) -> Result<Option<Vec<u8>>, StoreError> {
        secrets_file::read_secrets(of).map_err(store_error)
    }

    fn write_secrets(&self, of: SecretsOf<'_>, data: Option<&[u8]>) -> Result<(), StoreError> {
        match data {
            Some(data) => secrets_file::write_secrets(of, data).map_err(store_error),
            None => self.discard_secrets(of),
        }
    }

    fn recipients(&self, root: &Path) -> Result<Vec<String>, StoreError> {
        secrets_file::read_recipients(root).map_err(store_error)
    }

    fn write_recipients(&self, root: &Path, recipients: &[String]) -> Result<(), StoreError> {
        secrets_file::write_recipients(root, recipients).map_err(store_error)
    }

    fn expected_access(&self, root: &Path) -> Result<ExpectedAccess, StoreError> {
        crate::access_file::read_expected_access(root).map_err(store_error)
    }

    fn write_expected_access(
        &self,
        root: &Path,
        access: &ExpectedAccess,
    ) -> Result<(), StoreError> {
        crate::access_file::write_expected_access(root, access).map_err(store_error)
    }

    fn contract(&self, root: &Path) -> Result<Option<Contract>, StoreError> {
        crate::schema_file::read_contract(root).map_err(store_error)
    }

    fn write_contract(&self, root: &Path, contract: &Contract) -> Result<(), StoreError> {
        crate::schema_file::write_contract(root, contract).map_err(store_error)
    }

    fn import_source(&self, root: &Path) -> Result<Option<ImportSource>, StoreError> {
        crate::import_source_file::read_import_source(root).map_err(store_error)
    }

    fn write_import_source(&self, root: &Path, source: &ImportSource) -> Result<(), StoreError> {
        crate::import_source_file::write_import_source(root, source).map_err(store_error)
    }

    fn open_project(&self, root: &Path) -> Result<OpenedProject, StoreError> {
        project_file::load_project(root).map_err(store_error)
    }

    fn create_project(&self, root: &Path, name: &str) -> Result<OpenedProject, StoreError> {
        project_file::create_project(root, name).map_err(store_error)
    }

    fn change_project(
        &self,
        root: &Path,
        change: &ProjectChange,
    ) -> Result<OpenedProject, StoreError> {
        project_file::change_project(root, change).map_err(store_error)
    }

    fn temporary_root(&self) -> Result<PathBuf, StoreError> {
        Ok(temporary::temporary_root(&self.temporary_base))
    }

    fn move_collection(&self, from: &Path, to: &Path) -> Result<(), StoreError> {
        temporary::move_collection(from, to).map_err(store_error)
    }

    fn discard_temporary(&self, root: &Path) -> Result<(), StoreError> {
        temporary::discard(&self.temporary_base, root).map_err(store_error)
    }
}

impl FileStore {
    /// Discards a secrets file, if there is one.
    fn discard_secrets(&self, of: SecretsOf<'_>) -> Result<(), StoreError> {
        let path = secrets_file::secrets_path(of);
        if !path.exists() {
            return Ok(());
        }
        (self.discard)(&path)
            .map_err(|error| store_error(crate::error::StorageError::io(&path, error)))
    }
}

fn is_environment_file(path: &Path) -> bool {
    path.parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name == ENVIRONMENTS_FOLDER)
}

fn opened(loaded: LoadedCollection) -> OpenedCollection {
    OpenedCollection {
        root: loaded.root,
        collection: loaded.collection,
        environments: loaded.environments,
        flows: loaded.flows,
        locations: loaded
            .entries
            .into_iter()
            .map(|(id, entry)| {
                let location = Location {
                    path: entry.path,
                    read_only: entry.read_only,
                };
                (id, location)
            })
            .collect(),
        problems: loaded
            .problems
            .into_iter()
            .map(|problem| store_error(problem.error))
            .collect(),
    }
}

fn store_error(error: StorageError) -> StoreError {
    let (kind, path, detail) = match error {
        StorageError::Io { path, source } => (StoreErrorKind::Io, path, source.to_string()),
        StorageError::Toml { path, message } | StorageError::Json { path, message } => {
            (StoreErrorKind::Damaged, path, message)
        }
        StorageError::WrongFormat {
            path,
            expected,
            found,
        } => (
            StoreErrorKind::Damaged,
            path,
            format!("expected format {expected:?}, found {found:?}"),
        ),
        StorageError::Invalid {
            path,
            field,
            message,
        } => (StoreErrorKind::Damaged, path, format!("{field}: {message}")),
        StorageError::ReadOnly { path, version } => (
            StoreErrorKind::ReadOnly,
            path,
            format!("format version {version}"),
        ),
        StorageError::NotACollection { path } => (
            StoreErrorKind::NotACollection,
            path,
            "collection.toml missing".into(),
        ),
        StorageError::AlreadyExists { path } => (
            StoreErrorKind::AlreadyExists,
            path,
            "collection exists".into(),
        ),
        StorageError::NotAProject { path } => (
            StoreErrorKind::NotAProject,
            path,
            "project.toml missing".into(),
        ),
        StorageError::ProjectExists { path } => {
            (StoreErrorKind::ProjectExists, path, "project exists".into())
        }
        StorageError::NoRelativePath { path } => {
            (StoreErrorKind::OtherDrive, path, "on another drive".into())
        }
    };
    StoreError { kind, path, detail }
}

#[cfg(test)]
#[path = "tests/store.rs"]
mod tests;
