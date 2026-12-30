//! Updating an imported collection from a newer version of its source: an
//! `OpenAPI` description or another tool's export, from a URL or a file.
//! What is compared and what stays is decided in `cdog_interchange::update`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{MutexGuard, PoisonError};

use cdog_domain::collection::{Collection, Folder, ItemId, RequestDefaults};
use cdog_domain::source::ImportSource;
use cdog_interchange::contract::Contract;
use cdog_interchange::update::{AddedRequest, Taken, folder_named, source_of, update};
use url::Url;

use super::App;
use super::collections::{item_id_from, writable};
use crate::command::{CommandAck, QueryResult};
use crate::error::AppError;
use crate::ports::{BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretVault};
use crate::ports::{HistoryStore, OpenedCollection, ScriptAssist, SettingsStore};
use crate::resolve::resolve_url;
use crate::view::{LoginView, TakenFieldView};

/// A newer version of a source, compared but not taken over yet.
pub(super) struct PendingUpdate {
    collection: ItemId,
    imported: PendingImport,
}

/// The newer version and where it is from.
struct PendingImport {
    collection: Collection,
    /// What it says about responses.
    contract: Contract,
    /// Where it was downloaded from; `None` for a file.
    url: Option<Url>,
    /// The login entered for it, to be remembered or not.
    login: Option<LoginView>,
}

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
    /// Downloads `url` like [`App::import_from_url`] and compares an open
    /// collection with it. Without `login`, the remembered one is used.
    /// Nothing is written until
    /// [`Command::ApplyUpdate`](crate::Command::ApplyUpdate).
    ///
    /// # Errors
    /// As [`App::import_from_url`], or if the collection cannot be read.
    pub async fn check_update_from_url(
        &self,
        collection_id: &str,
        url: &str,
        login: Option<&LoginView>,
    ) -> Result<CommandAck, AppError> {
        let remembered = match login {
            Some(_) => None,
            None => self.source_login(&self.current(collection_id)?, &resolve_url(url)?)?,
        };
        let used = login.or(remembered.as_ref());
        let (imported, source_url) = self.download(url, used).await?;
        let imported = PendingImport {
            collection: imported.collection,
            contract: imported.contract,
            url: Some(source_url),
            login: login.cloned(),
        };
        self.check_update(collection_id, imported)
    }

    /// Compares an open collection with a file.
    pub(super) fn check_update_from_file(
        &self,
        collection_id: &str,
        file: &str,
    ) -> Result<CommandAck, AppError> {
        let imported = self.read_import(Path::new(file))?;
        let imported = PendingImport {
            collection: imported.collection,
            contract: imported.contract,
            url: None,
            login: None,
        };
        self.check_update(collection_id, imported)
    }

    /// The address the collection was imported or last updated from.
    pub(super) fn query_import_source(&self, collection_id: &str) -> Result<QueryResult, AppError> {
        let opened = self.current(collection_id)?;
        let source = self.inner.store.import_source(&opened.root)?;
        Ok(QueryResult::ImportSource {
            url: source.and_then(|source| source.url),
        })
    }

    fn check_update(
        &self,
        collection_id: &str,
        imported: PendingImport,
    ) -> Result<CommandAck, AppError> {
        let opened = self.current(collection_id)?;
        let known = self.inner.store.import_source(&opened.root)?;
        let known = known.unwrap_or_default().requests;
        let update = update(
            &opened.collection,
            &known,
            &imported.collection,
            &Taken::new(),
        );
        *self.pending_update() = Some(PendingUpdate {
            collection: opened.collection.id,
            imported,
        });
        Ok(CommandAck::UpdateChecked {
            notes: update.notes.into_iter().map(Into::into).collect(),
        })
    }

    /// Carries out the update that was checked last, with the user's
    /// decisions. It is compared anew: the collection may have changed.
    pub(super) fn apply_update(
        &self,
        collection_id: &str,
        taken: &[TakenFieldView],
    ) -> Result<CommandAck, AppError> {
        let store = &self.inner.store;
        let opened = self.current(collection_id)?;
        let taken = taken
            .iter()
            .map(|taken| Ok((item_id_from(&taken.request_id)?, taken.field.into())))
            .collect::<Result<Taken, AppError>>()?;
        // Stays there if something goes wrong, to try again.
        let mut pending = self.pending_update();
        let checked = pending
            .as_ref()
            .filter(|pending| pending.collection == opened.collection.id)
            .ok_or(AppError::NoUpdate)?;
        let known = store.import_source(&opened.root)?.unwrap_or_default();
        let update = update(
            &opened.collection,
            &known.requests,
            &checked.imported.collection,
            &taken,
        );
        // Everything that cannot be written is found before the first change.
        let changed = update
            .changed
            .iter()
            .map(|request| Ok((writable(&opened, request.id)?, request)))
            .collect::<Result<Vec<_>, AppError>>()?;
        if let PendingImport {
            url: Some(url),
            login: Some(login),
            ..
        } = &checked.imported
        {
            self.keep_source_login(&opened, url, login)?;
        }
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
            url: checked.imported.url.clone().map(Into::into).or(known.url),
            requests: update.source,
        };
        store.write_import_source(&opened.root, &source)?;
        if !checked.imported.contract.is_empty() {
            let imported = source_of(&checked.imported.collection);
            let contract = checked.imported.contract.moved(&imported, &source.requests);
            store.write_contract(&opened.root, &contract)?;
        }
        *pending = None;
        drop(pending);
        let opened = store.open(&opened.root)?;
        Ok(CommandAck::CollectionUpdated {
            collection: Box::new(self.view(&opened)),
        })
    }

    fn pending_update(&self) -> MutexGuard<'_, Option<PendingUpdate>> {
        self.inner
            .pending_update
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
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
    added: Vec<cdog_domain::environment::Variable>,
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

#[cfg(test)]
#[path = "../tests/app_update.rs"]
mod tests;
