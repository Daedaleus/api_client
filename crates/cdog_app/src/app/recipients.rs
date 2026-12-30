//! Who a collection's secrets are encrypted for (ADR S4): listing them with
//! the user's own key, and changing them, which re-encrypts all secrets.

use super::App;
use super::collections::location;
use crate::command::{CommandAck, QueryResult};
use crate::error::AppError;
use crate::ports::{
    BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretError, SecretValues,
    SecretVault, SecretsOf,
};
use crate::ports::{HistoryStore, ScriptAssist, SettingsStore};
use crate::view::RecipientsView;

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
    pub(super) fn query_recipients(&self, collection_id: &str) -> Result<QueryResult, AppError> {
        let opened = self.current(collection_id)?;
        // Creates the own key if there is none, so before listing them.
        let own = self.inner.vault.own_recipient()?;
        let keys = self.inner.vault.keys()?;
        Ok(QueryResult::Recipients {
            recipients: RecipientsView {
                own,
                mine: keys.into_iter().map(|key| key.public).collect(),
                recipients: self.inner.store.recipients(&opened.root)?,
                source_login: self.has_source_login(&opened)?,
            },
        })
    }

    /// Sets the recipients and re-encrypts the secrets of the collection and
    /// every environment for them. Everything is decrypted and encrypted before anything is
    /// written, so a secret the user cannot decrypt leaves all as it was.
    pub(super) fn set_recipients(
        &self,
        collection_id: &str,
        recipients: &[String],
    ) -> Result<CommandAck, AppError> {
        let opened = self.current(collection_id)?;
        let recipients = normalized(recipients);
        if recipients.is_empty() {
            return Err(SecretError::NoRecipients.into());
        }
        for recipient in &recipients {
            self.inner.vault.check_recipient(recipient)?;
        }
        if self.inner.store.recipients(&opened.root)? == recipients {
            return self.reload(&opened.root, None);
        }
        let mut places = vec![(SecretsOf::Collection(&opened.root), None)];
        for environment in &opened.environments {
            let file = &location(&opened, environment.id)?.path;
            places.push((SecretsOf::Environment(file), Some(&environment.name)));
        }
        let mut sealed: Vec<(SecretsOf<'_>, SecretValues)> = Vec::new();
        for (of, environment) in places {
            let Some(data) = self.inner.store.read_secrets(of)? else {
                continue;
            };
            let values =
                self.inner
                    .vault
                    .decrypt(&data)
                    .map_err(|reason| AppError::NotReencrypted {
                        environment: environment.cloned(),
                        reason,
                    })?;
            sealed.push((of, values));
        }
        let encrypted = sealed
            .iter()
            .map(|(of, values)| Ok((*of, self.inner.vault.encrypt(values, &recipients)?)))
            .collect::<Result<Vec<_>, AppError>>()?;
        self.inner
            .store
            .write_recipients(&opened.root, &recipients)?;
        for (of, data) in encrypted {
            self.inner.store.write_secrets(of, Some(&data))?;
        }
        self.reload(&opened.root, None)
    }
}

/// Trimmed, without empty lines and repeats, in the order given.
fn normalized(recipients: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for recipient in recipients.iter().map(|recipient| recipient.trim()) {
        if !recipient.is_empty() && !out.iter().any(|known| known == recipient) {
            out.push(recipient.to_owned());
        }
    }
    out
}

#[cfg(test)]
#[path = "../tests/app_recipients.rs"]
mod tests;
