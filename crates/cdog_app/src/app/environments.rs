//! Environments of open collections: creating and saving them, and their
//! variables for sending. Deleting goes through `delete_item`.

use cdog_domain::auth::{Auth, effective};
use cdog_domain::collection::ItemId;
use cdog_domain::environment::{Environment, Variable};
use cdog_domain::environment_tree::{can_belong_to, layers};
use cdog_domain::scope::Scope;
use cdog_domain::tls::{CertificateCheck, checks_certificates};
use cdog_domain::transport::{EffectiveTransport, TransportSettings};
use cdog_domain::usage::variable_uses;

use super::App;
use super::collections::{item_id_from, location, writable};
use super::item_secrets::ItemSecrets;
use super::secrets::{Unlocked, clear_secret_values};
use crate::command::{CommandAck, QueryResult};
use crate::error::{AppError, EnvironmentTreeError};
use crate::ports::{
    BrowserLogin, CollectionStore, HttpSender, OpenedCollection, ScriptRunner, SecretError,
    SecretVault,
};
use crate::ports::{HistoryStore, ScriptAssist, SettingsStore};
use crate::view::collection::non_empty;
use crate::view::{EnvironmentDraft, SendContext, VariableDraft, VariableUseView};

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
    pub(super) fn create_environment(
        &self,
        collection_id: &str,
        name: &str,
        parent: Option<&str>,
    ) -> Result<CommandAck, AppError> {
        let name = non_empty(name)?;
        let opened = self.current(collection_id)?;
        let mut environment = Environment::new(name);
        if let Some(parent) = parent {
            environment.parent = Some(find(&opened, item_id_from(parent)?)?.id);
        }
        self.inner
            .store
            .create_environment(&opened.root, &environment)?;
        self.reload(&opened.root, Some(environment.id))
    }

    pub(super) fn save_environment(
        &self,
        collection_id: &str,
        draft: &EnvironmentDraft,
    ) -> Result<CommandAck, AppError> {
        let opened = self.current(collection_id)?;
        let mut environment = draft.to_environment()?;
        let stored = find(&opened, environment.id)?;
        // A parent that is gone already does not keep the rest from being saved.
        if let Some(parent) = environment.parent
            && environment.parent != stored.parent
            && !can_belong_to(&opened.environments, environment.id, parent)
        {
            return Err(EnvironmentTreeError::Cycle.into());
        }
        let file = writable(&opened, environment.id)?;
        self.save_secrets(&opened.root, file, stored, &environment)?;
        clear_secret_values(&mut environment.variables);
        self.inner.store.save_environment(file, &environment)?;
        self.reload(&opened.root, None)
    }

    /// Which variables the requests expect from the collection or an
    /// environment. A flow that cannot be read only means a hint too many.
    pub(super) fn query_variable_uses(&self, collection_id: &str) -> Result<QueryResult, AppError> {
        let opened = self.current(collection_id)?;
        let flows: Vec<String> = opened
            .flows
            .iter()
            .filter_map(|flow| self.inner.store.read_text(&flow.path).ok())
            .collect();
        let uses = variable_uses(&opened.collection, &flows)
            .into_iter()
            .map(|(name, requests)| VariableUseView {
                name,
                request_ids: requests.iter().map(ToString::to_string).collect(),
            })
            .collect();
        Ok(QueryResult::VariableUses { uses })
    }

    /// The collection, request and environment a request is sent in, with
    /// their secrets decrypted if possible.
    pub(super) fn context(
        &self,
        context: Option<&SendContext>,
    ) -> Result<Option<Context>, AppError> {
        let Some(context) = context else {
            return Ok(None);
        };
        let mut opened = self.current(&context.collection_id)?;
        let request = context
            .request_id
            .as_deref()
            .map(item_id_from)
            .transpose()?;
        let mut unlocked = Vec::new();
        if let Some(id) = context.environment_id.as_deref() {
            let id = find(&opened, item_id_from(id)?)?.id;
            for environment in layers(&opened.environments, id) {
                let file = &location(&opened, environment.id)?.path;
                unlocked.push(self.unlock(file, environment.clone())?);
            }
        }
        let secrets = self.unlock_items(&opened, request)?;
        secrets.fill_collection(&mut opened.collection);
        Ok(Some(Context {
            opened,
            request,
            unlocked,
            secrets,
        }))
    }
}

/// Everything around a request being sent.
pub(super) struct Context {
    opened: OpenedCollection,
    request: Option<ItemId>,
    /// The chosen environment after those it belongs to, weakest first.
    unlocked: Vec<Unlocked>,
    /// The secrets of the collection, its folders and requests.
    secrets: ItemSecrets,
}

impl Context {
    /// Whether the certificate is checked: `own`, or inherited from the
    /// folders around the request and the collection.
    pub fn checks_certificates(&self, own: CertificateCheck) -> bool {
        let collection = &self.opened.collection;
        match self.request {
            Some(request) => collection.checks_certificates_for(request, own),
            None => checks_certificates([own, collection.certificate_check]),
        }
    }

    /// Redirects and time limit: `own`, or inherited from the folders around
    /// the request and the collection.
    pub fn transport(&self, own: &TransportSettings) -> EffectiveTransport {
        let collection = &self.opened.collection;
        match self.request {
            Some(request) => collection.transport_for(request, own),
            None => cdog_domain::transport::effective([own, &collection.transport]),
        }
    }

    /// The collection folder: relative file paths start here.
    pub fn root(&self) -> &std::path::Path {
        &self.opened.root
    }

    /// The authentication that applies: `own`, or inherited from the
    /// folders around the request and the collection.
    pub fn auth(&self, own: &Auth) -> Auth {
        let collection = &self.opened.collection;
        match self.request {
            Some(request) => collection.auth_for(request, own),
            None => effective([own, &collection.auth]).clone(),
        }
    }

    /// The request's own variables as edited, with the stored values of its
    /// secrets.
    pub fn own_variables(&self, drafts: &[VariableDraft]) -> Vec<Variable> {
        let mut variables = VariableDraft::to_variables(drafts);
        if let Some(request) = self.request {
            self.secrets.fill(request, &mut variables);
        }
        variables
    }

    /// Why a secret has no value: `is_secret` tells whether a list defines
    /// it. `None` if no list does.
    pub fn locked_secret(
        &self,
        own: &[Variable],
        is_secret: impl Fn(&[Variable]) -> bool,
    ) -> Option<SecretError> {
        let environment = self
            .unlocked
            .iter()
            .rev()
            .find(|unlocked| is_secret(&unlocked.environment.variables));
        let locked = match environment {
            Some(unlocked) => &unlocked.locked,
            None if self.item_lists(own).into_iter().any(is_secret) => &self.secrets.locked,
            None => return None,
        };
        Some(locked.clone().unwrap_or(SecretError::NoKey))
    }

    /// The values of all secrets that apply to the request, to mask them.
    pub fn secret_values(&self, own: &[Variable]) -> Vec<String> {
        let environments = self
            .unlocked
            .iter()
            .map(|unlocked| unlocked.environment.variables.as_slice());
        self.item_lists(own)
            .into_iter()
            .chain(environments)
            .flat_map(secret_values)
            .collect()
    }

    /// The variables of the collection, the folders around the request and
    /// the request.
    fn item_lists<'a>(&'a self, own: &'a [Variable]) -> Vec<&'a [Variable]> {
        let collection = &self.opened.collection;
        let mut lists = vec![collection.variables.as_slice(), own];
        if let Some(request) = self.request {
            let folders = collection.folders_around(request);
            lists.extend(folders.iter().map(|folder| folder.variables.as_slice()));
        }
        lists
    }

    /// The variable lists for the request, weakest first; `own` are the
    /// request's own variables as edited (see [`cdog_domain::scope`]).
    pub fn scope<'a>(&'a self, own: &'a [Variable]) -> Scope<'a> {
        let collection = &self.opened.collection;
        let mut scope = Scope::new().then(&collection.variables);
        for unlocked in &self.unlocked {
            scope = scope.then(&unlocked.environment.variables);
        }
        if let Some(request) = self.request {
            for folder in collection.folders_around(request) {
                scope = scope.then(&folder.variables);
            }
        }
        scope.then(own)
    }
}

fn find(opened: &OpenedCollection, id: ItemId) -> Result<&Environment, AppError> {
    opened
        .environments
        .iter()
        .find(|environment| environment.id == id)
        .ok_or(AppError::UnknownItem)
}

/// The values of the enabled secrets in `variables`.
pub(super) fn secret_values(variables: &[Variable]) -> impl Iterator<Item = String> {
    variables
        .iter()
        .filter(|variable| variable.secret && variable.enabled)
        .map(|variable| variable.value.clone())
}

/// The request's own variables as edited; the values of its stored secrets
/// are filled in.
pub(super) fn own_variables(context: Option<&Context>, drafts: &[VariableDraft]) -> Vec<Variable> {
    match context {
        Some(context) => context.own_variables(drafts),
        None => VariableDraft::to_variables(drafts),
    }
}

/// Every secret value that applies, to mask it.
pub(super) fn secrets_of(context: Option<&Context>, own: &[Variable]) -> Vec<String> {
    match context {
        Some(context) => context.secret_values(own),
        None => secret_values(own).collect(),
    }
}

#[cfg(test)]
#[path = "../tests/app_environments.rs"]
mod tests;
