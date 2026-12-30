//! `OpenAPI` 3.0 and 3.1 descriptions as collections.
//!
//! Every operation becomes a request, grouped in folders by its first tag
//! (in the order of the description's `tags`, then of appearance);
//! operations without a tag stay at the top. The first server becomes the
//! collection variable `baseUrl`, several become an environment each.
//! Examples fill parameters and bodies; types, allowed values and what a
//! request has no place for (further examples, responses) go into the docs.
//! Security schemes become auth with `{{token}}`, `{{username}}`,
//! `{{clientId}}` … – their values belong in an environment. Auth that most
//! operations or a whole folder share is set there and inherited.
//!
//! - this file: the tree.
//! - `servers`: `baseUrl` and environments.
//! - `request`: one operation as a request, with its `parameters` and `body`.
//! - `details`: parameters, fields and responses as docs, in a table.
//! - `responses`: responses as examples.
//! - `contract`: responses to check real ones against.
//! - `security`: security schemes as auth.
//! - `shared_auth`: auth moved to the collection and its folders.
//! - `schema`: `$ref`s and what schemas say; `example`: values built from them.
//! - `swagger2`: the predecessor, rewritten as `OpenAPI` 3 first.
//! - `left_out`: what is only pointed out.

mod body;
mod contract;
mod details;
mod example;
mod left_out;
mod parameters;
mod request;
mod responses;
mod schema;
mod security;
mod servers;
mod shared_auth;
pub(crate) mod swagger2;

use cdog_domain::auth::Auth;
use cdog_domain::collection::{Collection, Folder, Item, ItemId, Request};
use cdog_domain::environment::Variable;
use cdog_domain::tls::CertificateCheck;
use serde_json::Value;
use url::Url;

use crate::contract::{Contract, RequestContract};
use crate::import::{Imported, Skipped, SkippedKind};
use schema::Document;
use security::Security;

/// HTTP methods of a path item, in a stable order.
const METHODS: [&str; 8] = [
    "get", "post", "put", "patch", "delete", "head", "options", "trace",
];

/// Name of a description without a title.
const UNNAMED: &str = "OpenAPI";
/// Where the other files of a description are after `files` combined them.
pub(crate) const FILES: &str = "x-cdog-files";
/// The variable the server becomes.
const BASE_URL: &str = "baseUrl";

/// Converts an `OpenAPI` 3 description; `None` if `root` is none.
pub(crate) fn from_value(root: &Value, origin: Option<&Url>) -> Option<Imported> {
    let version = root.get("openapi")?.as_str()?;
    if !version.starts_with('3') {
        return None;
    }
    let document = Document::new(root);
    let name = root
        .pointer("/info/title")
        .and_then(Value::as_str)
        .unwrap_or(UNNAMED)
        .to_owned();
    let mut skipped = Vec::new();
    let server = servers::first(root, origin);
    let base_url = server.url;
    let security = Security::new(&document, &base_url);
    let mut auth = security
        .auth(root.get("security"), &name, &mut skipped)
        .unwrap_or(Auth::Inherit);
    let mut folders = Folders::new(root);
    let mut contract = Contract::default();
    for (path, path_item) in root
        .get("paths")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let path_item = document.resolve(path_item);
        for method in METHODS {
            let Some(operation) = path_item.get(method) else {
                continue;
            };
            let operation = document.resolve(operation);
            let converted = request::operation(
                &request::Shared {
                    document: &document,
                    security: &security,
                    auth: &auth,
                    base_url: &base_url,
                    origin,
                    needed: root.get("security"),
                },
                &request::Operation {
                    method,
                    path,
                    path_item,
                    spec: operation,
                },
                &mut skipped,
            );
            document_responses(&document, method, operation, &converted, &mut contract);
            let tag = operation
                .get("tags")
                .and_then(Value::as_array)
                .and_then(|tags| tags.first())
                .and_then(Value::as_str);
            folders.add(tag, Item::Request(converted));
        }
    }
    let mut items = folders.into_items();
    if shared_auth::is_undecided(&auth, &mut items) && skipped_no_auth(&skipped) {
        // Nothing says what needs it, so everything gets it.
        auth = security.declared(&name, &mut skipped).unwrap_or(auth);
    } else {
        shared_auth::share(&mut auth, &mut items);
    }
    if let Some(url) = server.relative {
        skipped.push(Skipped {
            item: name.clone(),
            what: SkippedKind::RelativeServer(url),
        });
    }
    let left_out = left_out::of(&document, root).into_iter();
    skipped.extend(left_out.map(|what| Skipped {
        item: name.clone(),
        what,
    }));
    Some(Imported {
        collection: Collection {
            transport: cdog_domain::transport::TransportSettings::default(),
            scripts: cdog_domain::script::Scripts::default(),
            id: ItemId::new(),
            items,
            variables: vec![Variable::plain(BASE_URL, base_url)],
            auth,
            certificate_check: CertificateCheck::Inherit,
            name,
            docs: root
                .pointer("/info/description")
                .and_then(Value::as_str)
                .map_or_default(|text| text.trim().to_owned()),
        },
        environments: servers::environments(root, origin),
        contract,
        skipped,
    })
}

/// Adds what `operation` says about the responses of `request`.
fn document_responses(
    document: &Document<'_>,
    method: &str,
    operation: &Value,
    request: &Request,
    contract: &mut Contract,
) {
    let documented = RequestContract {
        name: request.name.clone(),
        responses: contract::responses(document, method, operation, &mut contract.definitions),
    };
    contract.requests.insert(request.id, documented);
}

/// Requests by their tag.
struct Folders {
    folders: Vec<Folder>,
    untagged: Vec<Item>,
}

impl Folders {
    /// The declared tags in their order, with their descriptions.
    fn new(root: &Value) -> Self {
        let folders = root
            .get("tags")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|tag| {
                let name = tag.get("name").and_then(Value::as_str)?;
                Some(folder(name, details::described(tag)))
            })
            .collect();
        Self {
            folders,
            untagged: Vec::new(),
        }
    }

    fn add(&mut self, tag: Option<&str>, item: Item) {
        let Some(tag) = tag else {
            self.untagged.push(item);
            return;
        };
        if let Some(folder) = self.folders.iter_mut().find(|folder| folder.name == tag) {
            folder.items.push(item);
            return;
        }
        let mut folder = folder(tag, String::new());
        folder.items.push(item);
        self.folders.push(folder);
    }

    fn into_items(self) -> Vec<Item> {
        self.folders
            .into_iter()
            .filter(|folder| !folder.items.is_empty())
            .map(Item::Folder)
            .chain(self.untagged)
            .collect()
    }
}

fn folder(name: &str, docs: String) -> Folder {
    Folder {
        transport: cdog_domain::transport::TransportSettings::default(),
        scripts: cdog_domain::script::Scripts::default(),
        id: ItemId::new(),
        name: name.to_owned(),
        items: Vec::new(),
        variables: Vec::new(),
        auth: Auth::Inherit,
        certificate_check: CertificateCheck::Inherit,
        docs,
    }
}

/// Whether nothing was reported about auth.
fn skipped_no_auth(skipped: &[Skipped]) -> bool {
    !skipped
        .iter()
        .any(|skipped| matches!(skipped.what, SkippedKind::Auth(_)))
}

/// For reporting: what an unnamed item is called.
fn skipped(item: &str, what: crate::import::SkippedKind) -> Skipped {
    Skipped {
        item: item.to_owned(),
        what,
    }
}

#[cfg(test)]
#[path = "../tests/openapi.rs"]
mod tests;
