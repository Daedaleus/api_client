//! The user's own keys for secrets: listing, adding, choosing the own one
//! and removing (ADR S4). The keys themselves stay in the vault.

use std::path::Path;

use super::App;
use crate::command::{CommandAck, QueryResult};
use crate::error::AppError;
use crate::ports::{
    BrowserLogin, CollectionStore, HistoryStore, HttpSender, KeySource, ScriptAssist, ScriptRunner,
    SecretVault, SettingsStore,
};
use crate::view::{KeyDraft, KeyInput};

impl<H, S, V, B, R, A, Y, Z> App<H, S, V, B, R, A, Y, Z>
where
    H: HttpSender,
    S: CollectionStore,
    V: SecretVault,
    B: BrowserLogin,
    R: ScriptRunner,
    A: ScriptAssist,
    Y: HistoryStore,
    Z: SettingsStore,
{
    pub(super) fn query_keys(&self) -> Result<QueryResult, AppError> {
        Ok(QueryResult::Keys {
            keys: self.inner.vault.keys()?,
        })
    }

    pub(super) fn import_key(&self, draft: &KeyDraft) -> Result<CommandAck, AppError> {
        let source = match &draft.key {
            KeyInput::File { path } => KeySource::File(Path::new(path)),
            KeyInput::Text { text } => KeySource::Text(text),
        };
        let passphrase = draft.passphrase.as_deref().filter(|text| !text.is_empty());
        self.inner.vault.import_key(source, passphrase)?;
        self.keys_changed()
    }

    pub(super) fn use_key(&self, public: &str) -> Result<CommandAck, AppError> {
        self.inner.vault.use_as_own_key(public)?;
        self.keys_changed()
    }

    /// Passphrases in the settings may still be encrypted for the key that
    /// goes away, so they are encrypted for the own key first.
    pub(super) fn remove_key(&self, public: &str) -> Result<CommandAck, AppError> {
        self.renew_passphrases()?;
        self.inner.vault.remove_key(public)?;
        self.keys_changed()
    }

    fn keys_changed(&self) -> Result<CommandAck, AppError> {
        Ok(CommandAck::KeysChanged {
            keys: self.inner.vault.keys()?,
        })
    }
}

#[cfg(test)]
#[path = "../tests/app_keys.rs"]
mod tests;
