//! Updating an imported collection from a newer version of its source: an
//! `OpenAPI` description or another tool's export, from a URL or a file.
//! What is compared and what stays is decided in `ac_interchange::update`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ac_domain::collection::{Collection, Folder, RequestDefaults};
use ac_domain::source::{ImportSource, SourceField};
use ac_interchange::update::{AddedRequest, Note, NoteKind, folder_named, update};

use super::App;
use super::collections::writable;
use crate::command::{CommandAck, QueryResult};
use crate::error::AppError;
use crate::ports::{BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretVault};
use crate::ports::{HistoryStore, OpenedCollection, ScriptAssist, SettingsStore};
use crate::text::{UserText, keys};
use crate::view::LoginView;

impl<
    H: HttpSender,
    S: CollectionStore,
    V: SecretVault,
    B: BrowserLogin,
    R: ScriptRunner,
    A: ScriptAssist,
    Y: HistoryStore,
    Z: SettingsStore,
> App<H, S, V, B, R, A, Y, Z>
{
    /// Downloads `url` like [`App::import_from_url`] and updates an open
    /// collection with it instead of creating a new one.
    ///
    /// # Errors
    /// As [`App::import_from_url`], or if the collection cannot be written.
    pub async fn update_from_url(
        &self,
        collection_id: &str,
        url: &str,
        login: Option<&LoginView>,
    ) -> Result<CommandAck, AppError> {
        let (imported, source_url) = self.download(url, login).await?;
        self.update_collection(collection_id, &imported.collection, Some(source_url))
    }

    /// Updates an open collection from a file.
    pub(super) fn update_from_file(
        &self,
        collection_id: &str,
        file: &str,
    ) -> Result<CommandAck, AppError> {
        let imported = self.read_import(Path::new(file))?;
        self.update_collection(collection_id, &imported.collection, None)
    }

    /// The address the collection was imported or last updated from.
    pub(super) fn query_import_source(&self, collection_id: &str) -> Result<QueryResult, AppError> {
        let opened = self.current(collection_id)?;
        let source = self.inner.store.import_source(&opened.root)?;
        Ok(QueryResult::ImportSource {
            url: source.and_then(|source| source.url),
        })
    }

    fn update_collection(
        &self,
        collection_id: &str,
        imported: &Collection,
        url: Option<String>,
    ) -> Result<CommandAck, AppError> {
        let store = &self.inner.store;
        let opened = self.current(collection_id)?;
        let known = store.import_source(&opened.root)?.unwrap_or_default();
        let update = update(&opened.collection, &known.requests, imported);
        // Everything that cannot be written is found before the first change.
        let changed = update
            .changed
            .iter()
            .map(|request| Ok((writable(&opened, request.id)?, request)))
            .collect::<Result<Vec<_>, AppError>>()?;
        if !update.variables.is_empty() {
            writable(&opened, opened.collection.id)?;
            let defaults = with_variables(&opened.collection, update.variables);
            store.save_collection_defaults(&opened.root, &defaults)?;
        }
        for (file, request) in changed {
            store.save_request(file, request)?;
        }
        self.create_added(&opened, &update.added)?;
        let source = ImportSource {
            url: url.or(known.url),
            requests: update.source,
        };
        store.write_import_source(&opened.root, &source)?;
        let opened = store.open(&opened.root)?;
        Ok(CommandAck::CollectionUpdated {
            collection: Box::new(self.view(&opened)),
            notes: update.notes.iter().map(note_text).collect(),
        })
    }

    /// Creates the new requests in the folders of the same name, or in new
    /// ones.
    fn create_added(
        &self,
        opened: &OpenedCollection,
        added: &[AddedRequest],
    ) -> Result<(), AppError> {
        let store = &self.inner.store;
        // New folders by the names on the way to them.
        let mut created: HashMap<Vec<&str>, PathBuf> = HashMap::new();
        for AddedRequest { folders, request } in added {
            let mut dir = opened.root.clone();
            let mut items = Some(&opened.collection.items);
            let mut names = Vec::new();
            for folder in folders {
                names.push(folder.name.as_str());
                let existing = items.and_then(|items| folder_named(items, &folder.name));
                items = existing.map(|existing| &existing.items);
                dir = if let Some(existing) = existing {
                    writable(opened, existing.id)?.clone()
                } else if let Some(known) = created.get(&names) {
                    known.clone()
                } else {
                    let path = self.create_like(&dir, folder)?;
                    created.insert(names.clone(), path.clone());
                    path
                };
            }
            let _ = store.create_request(&dir, request)?;
        }
        Ok(())
    }

    /// A new folder in `parent` with the settings of `folder`.
    fn create_like(&self, parent: &Path, folder: &Folder) -> Result<PathBuf, AppError> {
        let store = &self.inner.store;
        let (path, id) = store.create_folder(parent, &folder.name)?;
        let defaults = RequestDefaults {
            variables: folder.variables.clone(),
            auth: folder.auth.clone(),
            certificate_check: folder.certificate_check,
            transport: folder.transport,
            scripts: folder.scripts.clone(),
            docs: folder.docs.clone(),
        };
        store.save_folder_defaults(&path, id, &folder.name, &defaults)?;
        Ok(path)
    }
}

/// What the collection passes on, with more variables.
fn with_variables(
    collection: &Collection,
    added: Vec<ac_domain::environment::Variable>,
) -> RequestDefaults {
    let mut variables = collection.variables.clone();
    variables.extend(added);
    RequestDefaults {
        variables,
        auth: collection.auth.clone(),
        certificate_check: collection.certificate_check,
        transport: collection.transport,
        scripts: collection.scripts.clone(),
        docs: collection.docs.clone(),
    }
}

/// What happened to a request, as shown to the user.
fn note_text(note: &Note) -> UserText {
    let key = match note.kind {
        NoteKind::Added => keys::UPDATE_ADDED,
        NoteKind::VariableAdded => keys::UPDATE_VARIABLE_ADDED,
        NoteKind::Gone => keys::UPDATE_GONE,
        NoteKind::Updated(field) => match field {
            SourceField::Name => keys::UPDATE_CHANGED_NAME,
            SourceField::Url => keys::UPDATE_CHANGED_URL,
            SourceField::Headers => keys::UPDATE_CHANGED_HEADERS,
            SourceField::Body => keys::UPDATE_CHANGED_BODY,
            SourceField::Docs => keys::UPDATE_CHANGED_DOCS,
        },
        NoteKind::Kept(field) => match field {
            SourceField::Name => keys::UPDATE_KEPT_NAME,
            SourceField::Url => keys::UPDATE_KEPT_URL,
            SourceField::Headers => keys::UPDATE_KEPT_HEADERS,
            SourceField::Body => keys::UPDATE_KEPT_BODY,
            SourceField::Docs => keys::UPDATE_KEPT_DOCS,
        },
    };
    UserText::new(key).with("item", note.item.clone())
}

#[cfg(test)]
#[path = "../tests/app_update.rs"]
mod tests;
