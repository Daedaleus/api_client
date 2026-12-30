//! Updating a collection from a newer version of what it was imported from.
//!
//! A three-way comparison per request and field: what the source had at the
//! last import (as fingerprints), what the collection has now, and what the
//! source has now. Fields the user did not touch follow the source; the
//! others stay and are pointed out, unless the user chose the source's. Auth, scripts, settings and the values
//! of variables are always the user's. Nothing is ever deleted.

use std::collections::HashSet;
use std::fmt::Write as _;

use cdog_domain::auth::Auth;
use cdog_domain::collection::{Body, Collection, Folder, Item, ItemId, Request};
use cdog_domain::environment::Variable;
use cdog_domain::source::{Fingerprints, SourceField, SourceRequest};
use sha2::{Digest, Sha256};

use crate::wsdl::Version;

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
    /// The method of a request.
    pub method: Option<String>,
    /// The request, if it is in the collection already.
    pub request: Option<ItemId>,
    /// What happened.
    pub kind: NoteKind,
    /// Both versions of the field, for [`NoteKind::Updated`] and
    /// [`NoteKind::Kept`].
    pub versions: Option<Versions>,
}

/// A field as text, to compare by eye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Versions {
    /// As it is in the collection.
    pub mine: String,
    /// As it is in the source.
    pub theirs: String,
}

/// Fields that follow the source although the user changed them.
pub type Taken = HashSet<(ItemId, SourceField)>;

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
/// the app kept track). Where both changed a field, the user's stays unless
/// it is in `taken`.
#[must_use]
pub fn update(
    current: &Collection,
    known: &[SourceRequest],
    imported: &Collection,
    taken: &Taken,
) -> Update {
    let mut candidates = candidates(current, known);
    let incoming = requests(&imported.items);
    let known_as = match_up(&mut candidates, &incoming);
    let mut update = Update::default();
    for variable in &imported.variables {
        if add_missing(&current.variables, variable, &mut update.variables) {
            update.notes.push(Note {
                item: variable.name.clone(),
                method: None,
                request: None,
                kind: NoteKind::VariableAdded,
                versions: None,
            });
        }
    }
    for ((folders, request), matched) in incoming.into_iter().zip(known_as) {
        let Some(matched) = matched.map(|index| &candidates[index]) else {
            update.note(request, None, NoteKind::Added);
            update.source.push(source_request(request, request.id));
            update
                .added
                .push(added(current, imported, &folders, request));
            continue;
        };
        // Known, but not there any more: the user deleted it.
        if let Some(Item::Request(existing)) = current.find(matched.id) {
            update.merge(existing, matched.base.as_ref(), request, taken);
        }
        update.source.push(source_request(request, matched.id));
    }
    for gone in candidates.into_iter().filter(|known| !known.used) {
        if let (Some(fingerprints), Some(Item::Request(request))) =
            (gone.base, current.find(gone.id))
        {
            update.note(request, Some(request.id), NoteKind::Gone);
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
    fn note(&mut self, request: &Request, id: Option<ItemId>, kind: NoteKind) {
        self.notes.push(Note {
            item: request.name.clone(),
            method: Some(request.method.as_str().to_owned()),
            request: id,
            kind,
            versions: None,
        });
    }

    /// Takes over the fields of `new` the user did not touch or wants.
    fn merge(
        &mut self,
        existing: &Request,
        base: Option<&Fingerprints>,
        new: &Request,
        taken: &Taken,
    ) {
        let mut merged = existing.clone();
        let (now, wanted) = (fingerprints(existing), fingerprints(new));
        for field in SourceField::ALL {
            if now.get(field) == wanted.get(field) {
                continue;
            }
            let base = base.map(|base| base.get(field));
            // Only the user changed it.
            if base == Some(wanted.get(field)) {
                continue;
            }
            let follows = base == Some(now.get(field)) || taken.contains(&(existing.id, field));
            let kind = if follows {
                take(&mut merged, new, field);
                NoteKind::Updated(field)
            } else {
                NoteKind::Kept(field)
            };
            self.notes.push(Note {
                item: existing.name.clone(),
                method: Some(existing.method.as_str().to_owned()),
                request: Some(existing.id),
                kind,
                versions: Some(Versions {
                    mine: field_text(existing, field),
                    theirs: field_text(new, field),
                }),
            });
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
            // SOAP operations differ in nothing but the name.
            let only_name = !by_name && Version::of_body(&request.body).is_some();
            if matched.is_some() || only_name {
                continue;
            }
            let (key, name) = (key(request), fingerprint(request, SourceField::Name));
            *matched = candidates.iter().position(|known| {
                !known.used && is_same_key(&known.key, &key) && (!by_name || known.name == name)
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

/// `field` as the user reads it.
fn field_text(request: &Request, field: SourceField) -> String {
    match field {
        SourceField::Name => request.name.clone(),
        SourceField::Url => format!("{} {}", request.method.as_str(), request.url),
        SourceField::Headers => lines(
            request
                .headers
                .iter()
                .map(|header| (header.enabled, format!("{}: {}", header.name, header.value))),
        ),
        SourceField::Body => body_text(&request.body),
        SourceField::Docs => request.docs.clone(),
    }
}

fn body_text(body: &Body) -> String {
    match body {
        Body::None => String::new(),
        Body::Json(text) | Body::Text(text) => text.clone(),
        Body::Binary(path) => format!("@{path}"),
        Body::Form(fields) => lines(
            fields
                .iter()
                .map(|field| (field.enabled, format!("{}={}", field.name, field.value))),
        ),
        Body::Multipart(fields) => lines(fields.iter().map(|field| {
            let mark = if field.file { "@" } else { "" };
            let text = format!("{}={mark}{}", field.name, field.value);
            (field.enabled, text)
        })),
        Body::GraphQl(graphql) => [&graphql.operation, &graphql.query, &graphql.variables]
            .into_iter()
            .filter(|part| !part.trim().is_empty())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("\n\n"),
    }
}

/// One line per row; `# ` marks rows that are switched off.
fn lines(rows: impl Iterator<Item = (bool, String)>) -> String {
    rows.map(|(enabled, text)| if enabled { text } else { format!("# {text}") })
        .collect::<Vec<_>>()
        .join("\n")
}

/// What identifies a request in its source: method and URL without query
/// (names and parameters change more often than paths).
fn key(request: &Request) -> String {
    let path = request.url.split('?').next().unwrap_or_default();
    let key = format!("{} {path}", request.method.as_str());
    // A service can offer both versions at the same address.
    match Version::of_body(&request.body) {
        Some(version) => format!("{key}{}", soap_mark(version)),
        None => key,
    }
}

fn soap_mark(version: Version) -> String {
    format!(" ({})", version.name())
}

/// Whether both keys mean the same; up to version 0.6 SOAP was not marked.
fn is_same_key(known: &str, key: &str) -> bool {
    let unmarked = [Version::V11, Version::V12]
        .iter()
        .find_map(|version| key.strip_suffix(&soap_mark(*version)));
    known == key || unmarked == Some(known)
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
