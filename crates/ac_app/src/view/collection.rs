//! Collections and saved requests, prepared for the tree and the editor.
//! Ids travel as text (UUIDs); paths as text in the platform's notation.

use ac_domain::collection::{HeaderEntry, Item, Request};
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::ports::{Location, OpenedCollection, StoreError};
use crate::text::UserText;
use crate::view::{
    AuthDraft, BodyDraft, CertificateCheckView, EnvironmentDraft, ParamDraft, ScriptsDraft,
    TransportDraft, VariableDraft,
};

/// An open collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CollectionView {
    /// Collection id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Collection folder.
    pub root: String,
    /// Top-level folders and requests in display order.
    pub items: Vec<TreeItemView>,
    /// Environments, sorted by name.
    pub environments: Vec<EnvironmentDraft>,
    /// Names of its flows, sorted.
    pub flows: Vec<String>,
    /// Variables for every request of the collection.
    pub variables: Vec<VariableDraft>,
    /// Authentication for its requests.
    pub auth: AuthDraft,
    /// Certificate check for its requests.
    pub certificate_check: CertificateCheckView,
    /// Redirects and time limit for its requests.
    pub transport: TransportDraft,
    /// Scripts around its requests.
    pub scripts: ScriptsDraft,
    /// Documentation in Markdown.
    pub docs: String,
    /// Files that could not be loaded.
    pub problems: Vec<UserText>,
    /// Not saved yet (an import): lives in a temporary folder until saved
    /// with "save as", gone when closed or when the app ends.
    pub temporary: bool,
}

/// An entry of the request tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[expect(
    clippy::large_enum_variant,
    reason = "a view model built once per change and serialized; boxing buys nothing"
)]
pub enum TreeItemView {
    /// A folder.
    Folder {
        /// Folder id.
        id: String,
        /// Display name.
        name: String,
        /// Its settings are never written.
        read_only: bool,
        /// Contents in display order.
        items: Vec<TreeItemView>,
        /// Variables for the requests in the folder.
        variables: Vec<VariableDraft>,
        /// Authentication for the requests in the folder.
        auth: AuthDraft,
        /// Certificate check for the requests in the folder.
        certificate_check: CertificateCheckView,
        /// Redirects and time limit for the requests in the folder.
        transport: TransportDraft,
        /// Scripts around the requests in the folder.
        scripts: ScriptsDraft,
        /// Documentation in Markdown.
        docs: String,
    },
    /// A request.
    Request {
        /// Request id.
        id: String,
        /// Display name.
        name: String,
        /// Method, e.g. `GET`, for the label in the tree.
        method: String,
        /// URL as entered, for searching.
        url: String,
        /// The file is never written.
        read_only: bool,
    },
}

impl CollectionView {
    /// The tree of an opened collection.
    #[must_use]
    pub fn from_opened(opened: &OpenedCollection) -> Self {
        let collection = &opened.collection;
        Self {
            id: collection.id.to_string(),
            name: collection.name.clone(),
            root: opened.root.display().to_string(),
            items: tree(&collection.items, opened),
            environments: opened
                .environments
                .iter()
                .map(|environment| {
                    let read_only = opened
                        .locations
                        .get(&environment.id)
                        .is_some_and(|location| location.read_only);
                    EnvironmentDraft::from_environment(environment, read_only)
                })
                .collect(),
            flows: opened.flows.iter().map(|flow| flow.name.clone()).collect(),
            variables: VariableDraft::list(&collection.variables),
            auth: AuthDraft::from_auth(&collection.auth),
            certificate_check: CertificateCheckView::from_check(collection.certificate_check),
            transport: TransportDraft::from_settings(&collection.transport),
            scripts: ScriptsDraft::from_scripts(&collection.scripts),
            docs: collection.docs.clone(),
            problems: opened.problems.iter().map(StoreError::user_text).collect(),
            temporary: false,
        }
    }
}

fn tree(items: &[Item], opened: &OpenedCollection) -> Vec<TreeItemView> {
    let read_only = |id| {
        opened
            .locations
            .get(&id)
            .is_some_and(|location: &Location| location.read_only)
    };
    items
        .iter()
        .map(|item| match item {
            Item::Folder(folder) => TreeItemView::Folder {
                id: folder.id.to_string(),
                name: folder.name.clone(),
                read_only: read_only(folder.id),
                items: tree(&folder.items, opened),
                variables: VariableDraft::list(&folder.variables),
                auth: AuthDraft::from_auth(&folder.auth),
                certificate_check: CertificateCheckView::from_check(folder.certificate_check),
                transport: TransportDraft::from_settings(&folder.transport),
                scripts: ScriptsDraft::from_scripts(&folder.scripts),
                docs: folder.docs.clone(),
            },
            Item::Request(request) => TreeItemView::Request {
                id: request.id.to_string(),
                name: request.name.clone(),
                method: request.method.to_string(),
                url: request.url.clone(),
                read_only: read_only(request.id),
            },
        })
        .collect()
}

/// A saved request as the editor shows and returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RequestDraft {
    /// Request id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Method.
    pub method: String,
    /// URL as entered; may contain `{{variables}}`.
    pub url: String,
    /// Headers in the order they are sent.
    pub headers: Vec<HeaderDraft>,
    /// Body.
    pub body: BodyDraft,
    /// Variables of this request only.
    #[serde(default)]
    pub variables: Vec<VariableDraft>,
    /// Authentication, or inherited.
    #[serde(default)]
    pub auth: AuthDraft,
    /// Certificate check, or inherited.
    #[serde(default)]
    pub certificate_check: CertificateCheckView,
    /// Redirects and time limit, or inherited.
    #[serde(default)]
    pub transport: TransportDraft,
    /// Scripts before sending and after the response.
    #[serde(default)]
    pub scripts: ScriptsDraft,
    /// Documentation in Markdown.
    #[serde(default)]
    pub docs: String,
    /// Values of the path variables (`:name`) in the URL.
    #[serde(default)]
    pub path_params: Vec<ParamDraft>,
    /// Query parameters switched off (the others are part of the URL).
    #[serde(default)]
    pub disabled_query: Vec<ParamDraft>,
    /// The file is never written (set by the app, ignored when saving).
    #[serde(default)]
    pub read_only: bool,
}

/// A header of a [`RequestDraft`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct HeaderDraft {
    /// Name.
    pub name: String,
    /// Value.
    pub value: String,
    /// Sent with the request.
    pub enabled: bool,
}

impl HeaderDraft {
    /// The editor's view of a header.
    #[must_use]
    pub fn from_entry(header: &HeaderEntry) -> Self {
        Self {
            name: header.name.clone(),
            value: header.value.clone(),
            enabled: header.enabled,
        }
    }

    /// The header this row describes.
    #[must_use]
    pub fn to_entry(&self) -> HeaderEntry {
        HeaderEntry {
            name: self.name.clone(),
            value: self.value.clone(),
            enabled: self.enabled,
        }
    }
}

impl RequestDraft {
    /// The editor's view of `request`.
    #[must_use]
    pub fn from_request(request: &Request, read_only: bool) -> Self {
        Self {
            id: request.id.to_string(),
            name: request.name.clone(),
            method: request.method.to_string(),
            url: request.url.clone(),
            headers: request
                .headers
                .iter()
                .map(HeaderDraft::from_entry)
                .collect(),
            body: BodyDraft::from_body(&request.body),
            variables: VariableDraft::list(&request.variables),
            auth: AuthDraft::from_auth(&request.auth),
            certificate_check: CertificateCheckView::from_check(request.certificate_check),
            transport: TransportDraft::from_settings(&request.transport),
            scripts: ScriptsDraft::from_scripts(&request.scripts),
            docs: request.docs.clone(),
            path_params: ParamDraft::from_path(&request.path_params),
            disabled_query: ParamDraft::from_query(&request.disabled_query),
            read_only,
        }
    }

    /// The request the editor describes.
    ///
    /// # Errors
    /// If the id, name or method is not valid.
    pub fn to_request(&self) -> Result<Request, AppError> {
        Ok(Request {
            variables: VariableDraft::to_plain_variables(&self.variables),
            auth: self.auth.to_auth(),
            certificate_check: self.certificate_check.to_check(),
            transport: self.transport.to_settings(),
            scripts: self.scripts.to_scripts(),
            id: self.id.parse().map_err(|_| AppError::UnknownItem)?,
            name: non_empty(&self.name)?.to_owned(),
            method: self.method.trim().parse()?,
            url: self.url.clone(),
            headers: self.headers.iter().map(HeaderDraft::to_entry).collect(),
            body: self.body.to_body(),
            path_params: ParamDraft::to_path(&self.path_params),
            disabled_query: ParamDraft::to_query(&self.disabled_query),
            docs: self.docs.clone(),
            examples: Vec::new(),
        })
    }
}

/// `name` without surrounding spaces; empty names are refused.
///
/// # Errors
/// [`AppError::EmptyName`] if nothing but spaces is left.
pub fn non_empty(name: &str) -> Result<&str, AppError> {
    let name = name.trim();
    if name.is_empty() {
        Err(AppError::EmptyName)
    } else {
        Ok(name)
    }
}

#[cfg(test)]
#[path = "../tests/view_collection.rs"]
mod tests;
