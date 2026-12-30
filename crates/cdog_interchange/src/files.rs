//! A description spread over several files: which other files it refers to
//! (the caller reads them, this crate does no I/O), and all of them put into
//! one document.
//!
//! Only files next to the description are asked for: relative references for
//! a file on disk, the same server for a downloaded one. A description from
//! someone else must not make the app read or call anything else.

use std::collections::VecDeque;

use serde_json::{Map, Value};
use url::Url;

use crate::import::{ImportError, Imported, from_document, parse};
use crate::openapi::FILES;
use crate::wsdl;

/// How many other files are read at most.
const MAX_FILES: usize = 500;
/// What descriptions are written in.
const EXTENSIONS: [&str; 3] = [".json", ".yaml", ".yml"];
/// The same for those in XML.
const XML_EXTENSIONS: [&str; 3] = [".wsdl", ".xsd", ".xml"];
const FILE_SCHEME: &str = "file";

/// A file to import, with the others it refers to.
pub struct ImportFiles {
    location: Url,
    document: Value,
    files: Vec<File>,
    /// The files of a WSDL description, the first one first; empty for
    /// other formats.
    sources: Vec<wsdl::Source>,
    /// The namespace a file takes on from the one including it.
    adopted: Vec<(Url, String)>,
    wanted: VecDeque<Url>,
    /// Every address asked for so far.
    known: Vec<Url>,
}

struct File {
    location: Url,
    /// Its place in the combined document.
    key: String,
    document: Value,
}

impl ImportFiles {
    /// The file `text` at `location` (`file:` or `http(s):`).
    ///
    /// # Errors
    /// [`ImportError::Parse`] if it is neither JSON, YAML nor XML.
    pub fn new(text: &str, location: Url) -> Result<Self, ImportError> {
        let is_xml = wsdl::is_xml(text);
        let document = if is_xml { Value::Null } else { parse(text)? };
        let mut files = Self {
            sources: Vec::new(),
            adopted: Vec::new(),
            known: vec![location.clone()],
            location,
            files: Vec::new(),
            wanted: VecDeque::new(),
            document: Value::Null,
        };
        if is_xml {
            files.add_xml(files.location.clone(), text)?;
            return Ok(files);
        }
        // Only descriptions have references of this kind.
        if document.get("openapi").is_some() || document.get("swagger").is_some() {
            files.look_through(&document, &files.location.clone());
        }
        files.document = document;
        Ok(files)
    }

    /// The next file to read, until there is none.
    pub fn next_wanted(&mut self) -> Option<Url> {
        self.wanted.pop_front()
    }

    /// The content of a wanted file. One in another language counts as
    /// missing, like one that is never added: that is pointed out by
    /// [`Self::import`].
    pub fn add(&mut self, location: Url, text: &str) {
        if !self.sources.is_empty() {
            // What cannot be read counts as missing.
            let _ = self.add_xml(location, text);
            return;
        }
        let Ok(document) = parse(text) else {
            return;
        };
        self.look_through(&document, &location);
        self.files.push(File {
            key: self.key(&location),
            location,
            document,
        });
    }

    /// Converts everything read so far.
    ///
    /// # Errors
    /// [`ImportError`] if the file is none of the known formats.
    pub fn import(self) -> Result<Imported, ImportError> {
        if !self.sources.is_empty() {
            return wsdl::import(&self.sources);
        }
        let origin = (self.location.scheme() != FILE_SCHEME).then_some(&self.location);
        from_document(self.combined(), origin)
    }

    fn add_xml(&mut self, location: Url, text: &str) -> Result<(), ImportError> {
        let adopted = self.adopted.iter().find(|(file, _)| *file == location);
        let source = wsdl::Source {
            adopted: adopted.map(|(_, namespace)| namespace.clone()),
            ..wsdl::Source::new(text, location)
        };
        for reference in wsdl::references(&source)? {
            let Some(url) = neighbour(&source.location, &reference.file, &XML_EXTENSIONS) else {
                continue;
            };
            if let Some(namespace) = reference.adopts {
                self.adopted.push((url.clone(), namespace));
            }
            self.want(url);
        }
        self.sources.push(source);
        Ok(())
    }

    fn want(&mut self, url: Url) {
        if self.known.len() <= MAX_FILES && !self.known.contains(&url) {
            self.known.push(url.clone());
            self.wanted.push_back(url);
        }
    }

    /// Asks for the files `document` refers to.
    fn look_through(&mut self, document: &Value, location: &Url) {
        let mut references = Vec::new();
        file_references(document, &mut references);
        for reference in references {
            if let Some(url) = neighbour(location, reference, &EXTENSIONS) {
                self.want(url);
            }
        }
    }

    /// The name of the file, which also names the schema in it, e.g. `Pet`.
    fn key(&self, location: &Url) -> String {
        let name = location
            .path_segments()
            .and_then(|mut segments| segments.next_back())
            .unwrap_or_default();
        let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
        // As part of a JSON pointer.
        let name = name.replace(['~', '%'], "_");
        let taken = |key: &str| self.files.iter().any(|file| file.key == key);
        if !taken(&name) {
            return name;
        }
        // One more number than there are files, so one is free.
        (2..self.files.len() + 3)
            .map(|number| format!("{name}-{number}"))
            .find(|key| !taken(key))
            .unwrap_or(name)
    }

    /// One document: the other files below [`FILES`], references to them
    /// rewritten.
    fn combined(&self) -> Value {
        let mut combined = self.rewritten(&self.document, &self.location, "");
        if self.files.is_empty() {
            return combined;
        }
        let files: Map<String, Value> = self
            .files
            .iter()
            .map(|file| {
                let place = format!("/{FILES}/{}", file.key);
                let document = self.rewritten(&file.document, &file.location, &place);
                (file.key.clone(), document)
            })
            .collect();
        combined[FILES] = Value::Object(files);
        lift_sections(&mut combined);
        combined
    }

    /// `value` of the file at `location`, which is now at `place`.
    fn rewritten(&self, value: &Value, location: &Url, place: &str) -> Value {
        match value {
            Value::Object(object) => object
                .iter()
                .map(|(key, value)| {
                    let value = match value.as_str().filter(|_| key == "$ref") {
                        Some(reference) => self.reference(reference, location, place).into(),
                        None => self.rewritten(value, location, place),
                    };
                    (key.clone(), value)
                })
                .collect(),
            Value::Array(values) => values
                .iter()
                .map(|value| self.rewritten(value, location, place))
                .collect(),
            _ => value.clone(),
        }
    }

    fn reference(&self, reference: &str, location: &Url, place: &str) -> String {
        let (file, pointer) = reference.split_once('#').unwrap_or((reference, ""));
        if file.is_empty() {
            return format!("#{place}{pointer}");
        }
        let Some(url) = neighbour(location, file, &EXTENSIONS) else {
            return reference.to_owned();
        };
        if url == self.location {
            return format!("#{pointer}");
        }
        match self.files.iter().find(|file| file.location == url) {
            Some(file) => format!("#/{FILES}/{}{pointer}", file.key),
            None => reference.to_owned(),
        }
    }
}

/// The file parts of all `$ref`s.
fn file_references<'v>(value: &'v Value, found: &mut Vec<&'v str>) {
    match value {
        Value::Object(object) => {
            let reference = object.get("$ref").and_then(Value::as_str);
            let file = reference.and_then(|reference| reference.split('#').next());
            found.extend(file.filter(|file| !file.is_empty()));
            for value in object.values() {
                file_references(value, found);
            }
        }
        Value::Array(values) => {
            for value in values {
                file_references(value, found);
            }
        }
        _ => {}
    }
}

/// The address of `file` as seen from `location`, if it may be read: for a
/// file on disk a relative path (no other drive or network share), for a
/// downloaded one the same server.
fn neighbour(location: &Url, file: &str, extensions: &[&str]) -> Option<Url> {
    let url = location.join(file).ok()?;
    let same_place = url.scheme() == location.scheme()
        && url.host() == location.host()
        && url.port_or_known_default() == location.port_or_known_default();
    if !same_place {
        return None;
    }
    if location.scheme() == FILE_SCHEME {
        let path = url.path().to_ascii_lowercase();
        let absolute = file.starts_with(['/', '\\']) || file.contains(':');
        if absolute || !extensions.iter().any(|extension| path.ends_with(extension)) {
            return None;
        }
    }
    Some(url)
}

/// Puts whole sections that are in a file of their own (`paths: {$ref: …}`)
/// where they belong; other references are followed when they are read.
fn lift_sections(document: &mut Value) {
    let mut sections = vec!["/paths".to_owned(), "/components".to_owned()];
    while let Some(section) = sections.pop() {
        let target = document
            .pointer(&section)
            .and_then(|value| value.get("$ref")?.as_str()?.strip_prefix('#'))
            .and_then(|pointer| document.pointer(pointer))
            .cloned();
        if let (Some(target), Some(place)) = (target, document.pointer_mut(&section)) {
            *place = target;
        }
        if section == "/components" {
            let parts = document.pointer(&section).and_then(Value::as_object);
            let parts = parts.into_iter().flat_map(Map::keys);
            sections.extend(parts.map(|part| format!("/components/{part}")));
        }
    }
}

#[cfg(test)]
#[path = "tests/files.rs"]
mod tests;
