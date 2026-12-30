//! Secrets that belong to no environment: secret variables of the
//! collection, its folders and requests, and the login of the import source.
//! They share one encrypted file. Its entries are named after the owner:
//! `<item id>/<variable>` stays right when an item is renamed or moved.

use ac_domain::collection::{Collection, Item, ItemId};
use ac_domain::environment::Variable;
use url::Url;

use super::App;
use super::secrets::{fill, merged, secrets_changed};
use crate::command::CommandAck;
use crate::error::AppError;
use crate::ports::{
    BrowserLogin, CollectionStore, HttpSender, OpenedCollection, ScriptRunner, SecretError,
    SecretValues, SecretVault, SecretsOf,
};
use crate::ports::{HistoryStore, ScriptAssist, SettingsStore};
use crate::view::LoginView;

/// The login of the import source: where it is for, and its two parts.
const SOURCE_ORIGIN: &str = "source/origin";
const SOURCE_USERNAME: &str = "source/username";
const SOURCE_PASSWORD: &str = "source/password";
const SOURCE_KEYS: [&str; 3] = [SOURCE_ORIGIN, SOURCE_USERNAME, SOURCE_PASSWORD];

/// The secret values of a collection for sending.
#[derive(Default)]
pub(super) struct ItemSecrets {
    values: SecretValues,
    /// Why they could not be decrypted (plain variables still work).
    pub locked: Option<SecretError>,
}

impl ItemSecrets {
    /// Fills in the secret values among the `variables` of the item `id`.
    pub(super) fn fill(&self, id: ItemId, variables: &mut [Variable]) {
        fill(variables, |name| self.values.get(&key(id, name)).cloned());
    }

    /// Fills in the values of the collection and all its folders.
    pub(super) fn fill_collection(&self, collection: &mut Collection) {
        self.fill(collection.id, &mut collection.variables);
        self.fill_folders(&mut collection.items);
    }

    fn fill_folders(&self, items: &mut [Item]) {
        for item in items {
            if let Item::Folder(folder) = item {
                self.fill(folder.id, &mut folder.variables);
                self.fill_folders(&mut folder.items);
            }
        }
    }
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
    /// The secrets needed to send `request` (or a new one) of the
    /// collection. The file is only decrypted if one of its variables is a
    /// secret.
    pub(super) fn unlock_items(
        &self,
        opened: &OpenedCollection,
        request: Option<ItemId>,
    ) -> Result<ItemSecrets, AppError> {
        let collection = &opened.collection;
        let mut lists = vec![&collection.variables];
        if let Some(id) = request {
            let folders = collection.folders_around(id);
            lists.extend(folders.iter().map(|folder| &folder.variables));
            if let Some(Item::Request(request)) = collection.find(id) {
                lists.push(&request.variables);
            }
        }
        if !lists.into_iter().flatten().any(|variable| variable.secret) {
            return Ok(ItemSecrets::default());
        }
        match self.stored_secrets(SecretsOf::Collection(&opened.root)) {
            Ok(values) => Ok(ItemSecrets {
                values,
                locked: None,
            }),
            Err(AppError::Secret(reason)) => Ok(ItemSecrets {
                values: SecretValues::new(),
                locked: Some(reason),
            }),
            Err(error) => Err(error),
        }
    }

    /// Stores the secrets of the item `id`, whose variables change from
    /// `stored` to `edited`. Like [`App::save_secrets`], a secret without a
    /// value keeps its stored one, and nothing is rewritten without need.
    pub(super) fn save_item_secrets(
        &self,
        opened: &OpenedCollection,
        id: ItemId,
        stored: &[Variable],
        edited: &[Variable],
    ) -> Result<(), AppError> {
        if !secrets_changed(stored, edited) {
            return Ok(());
        }
        let of = SecretsOf::Collection(&opened.root);
        let mut all = self.stored_secrets(of)?;
        let kept = take(&mut all, id);
        forget_deleted(&mut all, opened);
        let changed = merged(edited, kept);
        all.extend(changed.into_iter().map(|(name, v)| (key(id, &name), v)));
        self.write_values(&opened.root, of, &all)
    }

    /// Gives copied items the secrets of their originals (`(from, to)`).
    /// Secrets the user cannot decrypt stay out: the copy asks for them when
    /// it is sent.
    pub(super) fn copy_item_secrets(
        &self,
        opened: &OpenedCollection,
        copies: &[(ItemId, ItemId)],
    ) -> Result<(), AppError> {
        let of = SecretsOf::Collection(&opened.root);
        let mut all = match self.stored_secrets(of) {
            Ok(all) => all,
            Err(AppError::Secret(_)) => return Ok(()),
            Err(error) => return Err(error),
        };
        let mut copied = SecretValues::new();
        for &(from, to) in copies {
            let values = take(&mut all.clone(), from);
            copied.extend(values.into_iter().map(|(name, v)| (key(to, &name), v)));
        }
        if copied.is_empty() {
            return Ok(());
        }
        all.extend(copied);
        self.write_values(&opened.root, of, &all)
    }

    /// The remembered login for `url`: only for the server it was entered
    /// for. One that cannot be decrypted counts as none; the server then
    /// asks for it.
    pub(super) fn source_login(
        &self,
        opened: &OpenedCollection,
        url: &Url,
    ) -> Result<Option<LoginView>, AppError> {
        let mut values = match self.stored_secrets(SecretsOf::Collection(&opened.root)) {
            Ok(values) => values,
            Err(AppError::Secret(_)) => return Ok(None),
            Err(error) => return Err(error),
        };
        if values.get(SOURCE_ORIGIN) != Some(&origin(url)) {
            return Ok(None);
        }
        Ok(values
            .remove(SOURCE_USERNAME)
            .zip(values.remove(SOURCE_PASSWORD))
            .map(|(username, password)| LoginView {
                username,
                password,
                remember: true,
            }))
    }

    /// Whether a login of the import source is remembered (and readable).
    pub(super) fn has_source_login(&self, opened: &OpenedCollection) -> Result<bool, AppError> {
        match self.stored_secrets(SecretsOf::Collection(&opened.root)) {
            Ok(values) => Ok(values.contains_key(SOURCE_ORIGIN)),
            Err(AppError::Secret(_)) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Remembers `login` for the server of `url`, or forgets the stored one
    /// if the user does not want it to be remembered.
    pub(super) fn keep_source_login(
        &self,
        opened: &OpenedCollection,
        url: &Url,
        login: &LoginView,
    ) -> Result<(), AppError> {
        if !login.remember {
            return self.drop_source_login(opened);
        }
        let of = SecretsOf::Collection(&opened.root);
        let mut all = self.stored_secrets(of)?;
        all.insert(SOURCE_ORIGIN.into(), origin(url));
        all.insert(SOURCE_USERNAME.into(), login.username.clone());
        all.insert(SOURCE_PASSWORD.into(), login.password.clone());
        self.write_values(&opened.root, of, &all)
    }

    /// Forgets the login of the import source.
    pub(super) fn forget_source_login(&self, collection_id: &str) -> Result<CommandAck, AppError> {
        let opened = self.current(collection_id)?;
        self.drop_source_login(&opened)?;
        self.reload(&opened.root, None)
    }

    fn drop_source_login(&self, opened: &OpenedCollection) -> Result<(), AppError> {
        if !self.has_source_login(opened)? {
            return Ok(());
        }
        let of = SecretsOf::Collection(&opened.root);
        let mut all = self.stored_secrets(of)?;
        all.retain(|key, _| !SOURCE_KEYS.contains(&key.as_str()));
        self.write_values(&opened.root, of, &all)
    }
}

fn key(id: ItemId, name: &str) -> String {
    format!("{id}/{name}")
}

/// Removes the entries of the item `id` from `all`; their values by name.
fn take(all: &mut SecretValues, id: ItemId) -> SecretValues {
    let prefix = key(id, "");
    let (taken, rest) = std::mem::take(all)
        .into_iter()
        .partition::<SecretValues, _>(|(key, _)| key.starts_with(&prefix));
    *all = rest;
    taken
        .into_iter()
        .map(|(key, value)| (key[prefix.len()..].to_owned(), value))
        .collect()
}

/// Removes entries of items that are gone. If a file could not be loaded,
/// its item only seems to be gone: then everything stays.
fn forget_deleted(all: &mut SecretValues, opened: &OpenedCollection) {
    if !opened.problems.is_empty() {
        return;
    }
    let collection = &opened.collection;
    all.retain(|key, _| {
        let owner = key.split('/').next().and_then(|id| id.parse().ok());
        owner.is_none_or(|id| id == collection.id || collection.find(id).is_some())
    });
}

/// Scheme, host and port: where a login may be sent.
fn origin(url: &Url) -> String {
    url.origin().ascii_serialization()
}

#[cfg(test)]
#[path = "../tests/app_item_secrets.rs"]
mod tests;
