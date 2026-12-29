//! Updating a collection from a newer version of what it was imported from.
//!
//! A three-way comparison per request and field: what the source had at the
//! last import (as fingerprints), what the collection has now, and what the
//! source has now. Fields the user did not touch follow the source; the
//! others stay and are pointed out. Auth, scripts, settings and the values
//! of variables are always the user's. Nothing is ever deleted.

use std::fmt::Write as _;

use ac_domain::auth::Auth;
use ac_domain::collection::{Body, Collection, Folder, Item, ItemId, Request};
use ac_domain::environment::Variable;
use ac_domain::source::{Fingerprints, SourceField, SourceRequest};
use sha2::{Digest, Sha256};

/// Bytes of the hash that are kept: enough to tell versions of a field
/// apart, short enough for readable diffs.
const FINGERPRINT_BYTES: usize = 8;

/// What has to change in the collection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Update {
    /// Requests with new contents.
    pub changed: Vec<Request>,
    /// Requests that are new in the source.
    pub added: Vec<AddedRequest>,
    /// Collection variables that are new in the source.
    pub variables: Vec<Variable>,
    /// The requests of the source as they are now, for the next update.
    pub source: Vec<SourceRequest>,
    /// What to tell the user, in the order of the source.
    pub notes: Vec<Note>,
}

/// A request to create.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedRequest {
    /// The folders around it, outermost first (without their items). Those
    /// the collection has no folder of that name for are created.
    pub folders: Vec<Folder>,
    /// The request.
    pub request: Request,
}

/// Something that happened to a request or variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// Its name.
    pub item: String,
    /// What happened.
    pub kind: NoteKind,
}

/// Kinds of [`Note`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    /// The request is new.
    Added,
    /// The collection variable is new.
    VariableAdded,
    /// The field was taken from the source.
    Updated(SourceField),
    /// The source changed the field, but so did the user: it stays.
    Kept(SourceField),
    /// The request is no longer in the source; it stays.
    Gone,
}

/// A request the source may be talking about.
struct Known {
    key: String,
    name: String,
    id: ItemId,
    /// Its fields at the last import; `None` if that is not known.
    base: Option<Fingerprints>,
    used: bool,
}

/// The requests of a collection that was just imported.
#[must_use]
pub fn source_of(collection: &Collection) -> Vec<SourceRequest> {
    requests(&collection.items)
        .into_iter()
        .map(|(_, request)| source_request(request, request.id))
        .collect()
}

/// Compares `imported`, a new version of the source, with the collection
/// as it is now and as it was imported (`known`; empty if that was before
/// the app kept track).
#[must_use]
pub fn update(current: &Collection, known: &[SourceRequest], imported: &Collection) -> Update {
    let mut candidates = candidates(current, known);
    let incoming = requests(&imported.items);
    let known_as = match_up(&mut candidates, &incoming);
    let mut update = Update::default();
    for variable in &imported.variables {
        if add_missing(&current.variables, variable, &mut update.variables) {
            update.note(&variable.name, NoteKind::VariableAdded);
        }
    }
    for ((folders, request), matched) in incoming.into_iter().zip(known_as) {
        let Some(matched) = matched.map(|index| &candidates[index]) else {
            update.note(&request.name, NoteKind::Added);
            update.source.push(source_request(request, request.id));
            update
                .added
                .push(added(current, imported, &folders, request));
            continue;
        };
        // Known, but not there any more: the user deleted it.
        if let Some(Item::Request(existing)) = current.find(matched.id) {
            update.merge(existing, matched.base.as_ref(), request);
        }
        update.source.push(source_request(request, matched.id));
    }
    for gone in candidates.into_iter().filter(|known| !known.used) {
        if let (Some(fingerprints), Some(item)) = (gone.base, current.find(gone.id)) {
            update.note(item.name(), NoteKind::Gone);
            update.source.push(SourceRequest {
                key: gone.key,
                id: gone.id,
                fingerprints,
            });
        }
    }
    update
}

impl Update {
    fn note(&mut self, item: &str, kind: NoteKind) {
        self.notes.push(Note {
            item: item.to_owned(),
            kind,
        });
    }

    /// Takes over the fields of `new` the user did not touch.
    fn merge(&mut self, existing: &Request, base: Option<&Fingerprints>, new: &Request) {
        let mut merged = existing.clone();
        let (now, wanted) = (fingerprints(existing), fingerprints(new));
        for field in SourceField::ALL {
            if now.get(field) == wanted.get(field) {
                continue;
            }
            match base.map(|base| base.get(field)) {
                Some(base) if base == now.get(field) => {
                    take(&mut merged, new, field);
                    self.note(&existing.name, NoteKind::Updated(field));
                }
                // Only the user changed it.
                Some(base) if base == wanted.get(field) => {}
                _ => self.note(&existing.name, NoteKind::Kept(field)),
            }
        }
        // A new URL or body may use variables that are new, too.
        let mut missing = Vec::new();
        for variable in &new.variables {
            add_missing(&existing.variables, variable, &mut missing);
        }
        merged.variables.append(&mut missing);
        if merged != *existing {
            self.changed.push(merged);
        }
    }
}

/// The requests known from the last import, then the others of the
/// collection.
fn candidates(current: &Collection, known: &[SourceRequest]) -> Vec<Known> {
    let recorded = known.iter().map(|request| Known {
        key: request.key.clone(),
        name: request.fingerprints.get(SourceField::Name).to_owned(),
        id: request.id,
        base: Some(request.fingerprints.clone()),
        used: false,
    });
    let others = requests(&current.items)
        .into_iter()
        .map(|(_, request)| request)
        .filter(|request| known.iter().all(|known| known.id != request.id))
        .map(|request| Known {
            key: key(request),
            name: fingerprint(request, SourceField::Name),
            id: request.id,
            base: None,
            used: false,
        });
    recorded.chain(others).collect()
}

/// The candidate for each request of the source. Several may have the same
/// method and URL: then those with the same name belong together first.
fn match_up(candidates: &mut [Known], incoming: &[(Vec<&Folder>, &Request)]) -> Vec<Option<usize>> {
    let mut matches = vec![None; incoming.len()];
    for by_name in [true, false] {
        for (matched, (_, request)) in matches.iter_mut().zip(incoming) {
            if matched.is_some() {
                continue;
            }
            let (key, name) = (key(request), fingerprint(request, SourceField::Name));
            *matched = candidates.iter().position(|known| {
                !known.used && known.key == key && (!by_name || known.name == name)
            });
            if let Some(index) = *matched {
                candidates[index].used = true;
            }
        }
    }
    matches
}

/// `request` with the folders it goes into. If it relies on auth of the
/// source's collection or folders that this collection does not have, it
/// gets that auth itself.
fn added(
    current: &Collection,
    imported: &Collection,
    folders: &[&Folder],
    request: &Request,
) -> AddedRequest {
    let mut around = vec![&current.auth];
    let mut items = Some(&current.items);
    for folder in folders {
        let existing = items.and_then(|items| folder_named(items, &folder.name));
        around.push(existing.map_or(&folder.auth, |existing| &existing.auth));
        items = existing.map(|existing| &existing.items);
    }
    let mut request = request.clone();
    if request.auth == Auth::Inherit && around.into_iter().all(|auth| *auth == Auth::Inherit) {
        let needed = imported.auth_for(request.id, &Auth::Inherit);
        if needed != Auth::None {
            request.auth = needed;
        }
    }
    AddedRequest {
        folders: folders
            .iter()
            .map(|folder| Folder {
                items: Vec::new(),
                ..(*folder).clone()
            })
            .collect(),
        request,
    }
}

/// The folder called `name` directly in `items`.
#[must_use]
pub fn folder_named<'a>(items: &'a [Item], name: &str) -> Option<&'a Folder> {
    items.iter().find_map(|item| match item {
        Item::Folder(folder) if folder.name == name => Some(folder),
        _ => None,
    })
}

/// Adds `variable` to `missing` if neither has one of that name.
fn add_missing(existing: &[Variable], variable: &Variable, missing: &mut Vec<Variable>) -> bool {
    let known = existing
        .iter()
        .chain(missing.iter())
        .any(|other| other.name == variable.name);
    if !known {
        missing.push(variable.clone());
    }
    !known
}

/// Every request with the folders around it, in display order.
fn requests(items: &[Item]) -> Vec<(Vec<&Folder>, &Request)> {
    let mut found = Vec::new();
    collect(items, &mut Vec::new(), &mut found);
    found
}

fn collect<'a>(
    items: &'a [Item],
    around: &mut Vec<&'a Folder>,
    found: &mut Vec<(Vec<&'a Folder>, &'a Request)>,
) {
    for item in items {
        match item {
            Item::Request(request) => found.push((around.clone(), request)),
            Item::Folder(folder) => {
                around.push(folder);
                collect(&folder.items, around, found);
                around.pop();
            }
        }
    }
}

fn take(request: &mut Request, new: &Request, field: SourceField) {
    match field {
        SourceField::Name => request.name.clone_from(&new.name),
        SourceField::Url => {
            request.method = new.method.clone();
            request.url.clone_from(&new.url);
        }
        SourceField::Headers => request.headers.clone_from(&new.headers),
        SourceField::Body => request.body = new.body.clone(),
        SourceField::Docs => request.docs.clone_from(&new.docs),
    }
}

/// What identifies a request in its source: method and URL without query
/// (names and parameters change more often than paths).
fn key(request: &Request) -> String {
    let path = request.url.split('?').next().unwrap_or_default();
    format!("{} {path}", request.method.as_str())
}

fn source_request(request: &Request, id: ItemId) -> SourceRequest {
    SourceRequest {
        key: key(request),
        id,
        fingerprints: fingerprints(request),
    }
}

fn fingerprints(request: &Request) -> Fingerprints {
    Fingerprints::new(|field| fingerprint(request, field))
}

/// A short hash of `field`. It is stored, so the text that is hashed must
/// stay the same in later versions of the app.
fn fingerprint(request: &Request, field: SourceField) -> String {
    let parts = match field {
        SourceField::Name => vec![request.name.clone()],
        SourceField::Url => vec![request.method.as_str().to_owned(), request.url.clone()],
        SourceField::Headers => request
            .headers
            .iter()
            .flat_map(|header| row(&header.name, &header.value, header.enabled))
            .collect(),
        SourceField::Body => body_parts(&request.body),
        SourceField::Docs => vec![request.docs.clone()],
    };
    let mut hash = Sha256::new();
    for part in parts {
        // Line ends and blanks around a text may change in files.
        hash.update(part.replace("\r\n", "\n").trim());
        hash.update([0]);
    }
    let mut text = String::with_capacity(FINGERPRINT_BYTES * 2);
    for byte in &hash.finalize()[..FINGERPRINT_BYTES] {
        // Writing to a string cannot fail.
        let _ = write!(text, "{byte:02x}");
    }
    text
}

fn body_parts(body: &Body) -> Vec<String> {
    let (kind, parts) = match body {
        Body::None => ("none", Vec::new()),
        Body::Json(text) => ("json", vec![text.clone()]),
        Body::Text(text) => ("text", vec![text.clone()]),
        Body::Binary(path) => ("binary", vec![path.clone()]),
        Body::Form(fields) => (
            "form",
            fields
                .iter()
                .flat_map(|field| row(&field.name, &field.value, field.enabled))
                .collect(),
        ),
        Body::Multipart(fields) => (
            "multipart",
            fields
                .iter()
                .flat_map(|field| {
                    let mut parts = row(&field.name, &field.value, field.enabled);
                    parts.push(field.file.to_string());
                    parts
                })
                .collect(),
        ),
        Body::GraphQl(graphql) => (
            "graphql",
            vec![
                graphql.query.clone(),
                graphql.variables.clone(),
                graphql.operation.clone(),
            ],
        ),
    };
    std::iter::once(kind.to_owned()).chain(parts).collect()
}

fn row(name: &str, value: &str, enabled: bool) -> Vec<String> {
    vec![name.to_owned(), value.to_owned(), enabled.to_string()]
}

#[cfg(test)]
#[path = "tests/update.rs"]
mod tests;
