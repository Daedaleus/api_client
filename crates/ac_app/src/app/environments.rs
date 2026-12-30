//! Environments of open collections: creating and saving them, and their
//! variables for sending. Deleting goes through `delete_item`.

use ac_domain::auth::{Auth, effective};
use ac_domain::collection::ItemId;
use ac_domain::environment::{Environment, Variable};
use ac_domain::scope::Scope;
use ac_domain::tls::{CertificateCheck, checks_certificates};
use ac_domain::transport::{EffectiveTransport, TransportSettings};
use ac_domain::usage::variable_uses;

use super::App;
use super::collections::{item_id_from, location, writable};
use super::item_secrets::ItemSecrets;
use super::secrets::{Unlocked, clear_secret_values};
use crate::command::{CommandAck, QueryResult};
use crate::error::AppError;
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
    ) -> Result<CommandAck, AppError> {
        let name = non_empty(name)?;
        let opened = self.current(collection_id)?;
        let environment = Environment::new(name);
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
        let unlocked = match context.environment_id.as_deref() {
            None => None,
            Some(id) => {
                let id = item_id_from(id)?;
                let environment = find(&opened, id)?.clone();
                let file = &location(&opened, id)?.path;
                Some(self.unlock(file, environment)?)
            }
        };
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
    unlocked: Option<Unlocked>,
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
            None => ac_domain::transport::effective([own, &collection.transport]),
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
        let locked = match &self.unlocked {
            Some(unlocked) if is_secret(&unlocked.environment.variables) => &unlocked.locked,
            _ if self.item_lists(own).into_iter().any(is_secret) => &self.secrets.locked,
            _ => return None,
        };
        Some(locked.clone().unwrap_or(SecretError::NoKey))
    }

    /// The values of all secrets that apply to the request, to mask them.
    pub fn secret_values(&self, own: &[Variable]) -> Vec<String> {
        let environment = self.unlocked.as_ref();
        let environment = environment.map(|unlocked| unlocked.environment.variables.as_slice());
        self.item_lists(own)
            .into_iter()
            .chain(environment)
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
    /// request's own variables as edited (see [`ac_domain::scope`]).
    pub fn scope<'a>(&'a self, own: &'a [Variable]) -> Scope<'a> {
        let collection = &self.opened.collection;
        let mut scope = Scope::new().then(&collection.variables);
        if let Some(unlocked) = &self.unlocked {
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
