//! Secret variable values (ADR S4): decrypted only for sending, encrypted
//! again when something with changed secrets is saved. The UI never receives
//! them. Those of environments are handled here, those of the collection,
//! its folders and requests in `item_secrets`.

use std::collections::BTreeSet;
use std::path::Path;

use cdog_domain::environment::{Environment, UnresolvedVariable, Variable};

use super::App;
use super::environments::Context;
use crate::error::AppError;
use crate::ports::{
    BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretError, SecretValues,
    SecretVault, SecretsOf,
};
use crate::ports::{HistoryStore, ScriptAssist, SettingsStore};

/// An environment for sending, with the secret values that could be
/// decrypted.
pub(super) struct Unlocked {
    pub environment: Environment,
    /// Why the secrets could not be decrypted (plain variables still work).
    pub locked: Option<SecretError>,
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
    /// Fills in the secret values of `environment`, whose file is `file`.
    pub(super) fn unlock(
        &self,
        file: &Path,
        environment: Environment,
    ) -> Result<Unlocked, AppError> {
        let mut unlocked = Unlocked {
            environment,
            locked: None,
        };
        if !unlocked.environment.has_secrets() {
            return Ok(unlocked);
        }
        match self.stored_secrets(SecretsOf::Environment(file)) {
            Ok(values) => fill(&mut unlocked.environment.variables, |name| {
                values.get(name).cloned()
            }),
            Err(AppError::Secret(reason)) => unlocked.locked = Some(reason),
            Err(error) => return Err(error),
        }
        Ok(unlocked)
    }

    /// Stores the secrets of `edited` next to `file`. A secret with an empty
    /// value keeps its stored value; `stored` is the environment as it is on
    /// disk. Unchanged secrets are not rewritten (encrypting twice never
    /// gives the same bytes, which would be noise in git).
    pub(super) fn save_secrets(
        &self,
        root: &Path,
        file: &Path,
        stored: &Environment,
        edited: &Environment,
    ) -> Result<(), AppError> {
        if !secrets_changed(&stored.variables, &edited.variables) {
            return Ok(());
        }
        let of = SecretsOf::Environment(file);
        let keeps = edited
            .variables
            .iter()
            .any(|variable| variable.secret && variable.value.is_empty());
        let kept = if keeps {
            self.stored_secrets(of)?
        } else {
            SecretValues::new()
        };
        self.write_values(root, of, &merged(&edited.variables, kept))
    }

    /// The decrypted values; none if there are no secrets.
    pub(super) fn stored_secrets(&self, of: SecretsOf<'_>) -> Result<SecretValues, AppError> {
        match self.inner.store.read_secrets(of)? {
            Some(data) => Ok(self.inner.vault.decrypt(&data)?),
            None => Ok(SecretValues::new()),
        }
    }

    /// Encrypts `values` for the recipients of the collection in `root`.
    pub(super) fn write_values(
        &self,
        root: &Path,
        of: SecretsOf<'_>,
        values: &SecretValues,
    ) -> Result<(), AppError> {
        if values.is_empty() {
            return Ok(self.inner.store.write_secrets(of, None)?);
        }
        let data = self.inner.vault.encrypt(values, &self.recipients(root)?)?;
        Ok(self.inner.store.write_secrets(of, Some(&data))?)
    }

    /// Who secrets of the collection are encrypted for; the first time only
    /// the user, who is then written to the recipients list.
    fn recipients(&self, root: &Path) -> Result<Vec<String>, AppError> {
        let recipients = self.inner.store.recipients(root)?;
        if !recipients.is_empty() {
            return Ok(recipients);
        }
        let own = vec![self.inner.vault.own_recipient()?];
        self.inner.store.write_recipients(root, &own)?;
        Ok(own)
    }
}

/// Gives every secret without a value the one `value` knows for its name.
pub(super) fn fill(variables: &mut [Variable], value: impl Fn(&str) -> Option<String>) {
    for variable in variables {
        if variable.secret
            && variable.value.is_empty()
            && let Some(value) = value(variable.name.trim())
        {
            variable.value = value;
        }
    }
}

/// Whether saving `edited` over `stored` changes secrets: a new value, or
/// other names.
pub(super) fn secrets_changed(stored: &[Variable], edited: &[Variable]) -> bool {
    let new_value = |variable: &Variable| variable.secret && !variable.value.is_empty();
    edited.iter().any(new_value) || secret_names(stored) != secret_names(edited)
}

/// The secrets of `edited`; those without a value keep the one in `kept`.
pub(super) fn merged(edited: &[Variable], mut kept: SecretValues) -> SecretValues {
    edited
        .iter()
        .filter(|variable| variable.secret)
        .filter_map(|variable| {
            let name = variable.name.trim();
            let value = if variable.value.is_empty() {
                kept.remove(name)?
            } else {
                variable.value.clone()
            };
            Some((name.to_owned(), value))
        })
        .collect()
}

/// Secret values never go to the store in plain text.
pub(super) fn clear_secret_values(variables: &mut [Variable]) {
    for variable in variables.iter_mut().filter(|variable| variable.secret) {
        variable.value.clear();
    }
}

fn secret_names(variables: &[Variable]) -> BTreeSet<&str> {
    variables
        .iter()
        .filter(|variable| variable.secret)
        .map(|variable| variable.name.trim())
        .collect()
}

/// A missing value for a secret is reported as such, with the reason it
/// could not be decrypted. `own` are the request's own variables.
pub(super) fn explain(error: AppError, context: Option<&Context>, own: &[Variable]) -> AppError {
    let AppError::UnresolvedVariable(UnresolvedVariable(name)) = &error else {
        return error;
    };
    let is_secret = |variables: &[Variable]| {
        variables
            .iter()
            .any(|variable| variable.secret && variable.enabled && variable.name.trim() == name)
    };
    let reason = match context {
        Some(context) => context.locked_secret(own, is_secret),
        None => is_secret(own).then_some(SecretError::NoKey),
    };
    match reason {
        Some(reason) => AppError::SecretUnavailable {
            name: name.clone(),
            reason,
        },
        None => error,
    }
}

#[cfg(test)]
#[path = "../tests/app_secrets.rs"]
mod tests;
