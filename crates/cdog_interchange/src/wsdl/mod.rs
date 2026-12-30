//! SOAP services described in WSDL 1.1, as collections.
//!
//! Every operation becomes a `POST` with a complete envelope, filled with
//! example values from the XML schema. Fields, their types and allowed
//! values go into the docs, the answer becomes an example. With one port (address and
//! SOAP version) the operations are at the top, else in a folder per port.
//! The server of the first port becomes the collection variable `baseUrl`.
//!
//! - this file: the files of a description and the collection.
//! - `service`: ports, operations and messages.
//! - `schema`: declarations in XML schemas; `sample`: messages built from them.
//! - `soap`: names of the SOAP protocol and the envelope.

mod sample;
mod schema;
mod service;
mod soap;

use cdog_domain::auth::Auth;
use cdog_domain::collection::{Collection, Folder, Item, ItemId};
use cdog_domain::environment::Variable;
use cdog_domain::script::Scripts;
use cdog_domain::tls::CertificateCheck;
use cdog_domain::transport::TransportSettings;
use roxmltree::{Document, Node};
use url::Url;

use crate::import::{ImportError, Imported, Skipped, SkippedKind};
use schema::Schemas;
use service::Service;
pub(crate) use soap::Version;

const WSDL: &str = "http://schemas.xmlsoap.org/wsdl/";
const WSDL_2: &str = "http://www.w3.org/ns/wsdl";
const SCHEMA: &str = "http://www.w3.org/2001/XMLSchema";
/// In the namespaces of WS-SecurityPolicy, whichever version.
const SECURITY_POLICY: &str = "ws-securitypolicy";
const WS_SECURITY: &str = "WS-Security";
/// Name of a description without one.
const UNNAMED: &str = "SOAP";
const BASE_URL: &str = "baseUrl";
/// Server of ports without an address.
const NO_SERVER: &str = "http://localhost";
/// Where a file is that was read without knowing its place.
const NOWHERE: &str = "file:///";

/// Namespace and local name.
type Name = (String, String);

/// A file of a description.
pub(crate) struct Source {
    pub text: String,
    pub location: Url,
    /// The namespace it takes on from the schema including it.
    pub adopted: Option<String>,
}

/// Another file a file refers to.
pub(crate) struct Reference {
    /// As written.
    pub file: String,
    /// The namespace it takes on if it has none.
    pub adopts: Option<String>,
}

impl Source {
    pub(crate) fn new(text: &str, location: Url) -> Self {
        Self {
            text: text.trim_start_matches('\u{feff}').trim_start().to_owned(),
            location,
            adopted: None,
        }
    }

    /// A description whose other files cannot be read.
    pub(crate) fn alone(text: &str, origin: Option<&Url>) -> Self {
        let nowhere = || Url::parse(NOWHERE).unwrap_or_else(|_| unreachable!("a valid address"));
        Self::new(text, origin.cloned().unwrap_or_else(nowhere))
    }

    fn parse(&self) -> Result<Document<'_>, ImportError> {
        Document::parse(&self.text).map_err(|error| ImportError::Parse(error.to_string()))
    }
}

/// Whether `text` is XML (or HTML) rather than JSON or YAML.
pub(crate) fn is_xml(text: &str) -> bool {
    text.trim_start_matches('\u{feff}')
        .trim_start()
        .starts_with('<')
}

/// The other files `source` refers to.
pub(crate) fn references(source: &Source) -> Result<Vec<Reference>, ImportError> {
    let document = source.parse()?;
    Ok(references_in(&document, source.adopted.as_deref()))
}

fn references_in(document: &Document<'_>, adopted: Option<&str>) -> Vec<Reference> {
    let nodes = document.descendants().filter_map(|node| {
        let name = node.tag_name();
        let (attribute, included) = match (name.namespace()?, name.name()) {
            (WSDL, "import") => ("location", false),
            (SCHEMA, "import") => ("schemaLocation", false),
            (SCHEMA, "include" | "redefine") => ("schemaLocation", true),
            _ => return None,
        };
        let schema = node.parent_element();
        let namespace = schema.and_then(|schema| schema.attribute("targetNamespace"));
        Some(Reference {
            file: node.attribute(attribute)?.to_owned(),
            adopts: namespace
                .or(adopted)
                .filter(|_| included)
                .map(str::to_owned),
        })
    });
    nodes.collect()
}

/// Converts a description; the first of `sources` is the one chosen.
pub(crate) fn import(sources: &[Source]) -> Result<Imported, ImportError> {
    let documents = sources
        .iter()
        .map(Source::parse)
        .collect::<Result<Vec<_>, _>>()?;
    let Some(root) = documents.first().map(Document::root_element) else {
        return Err(ImportError::Unknown);
    };
    if root.tag_name().namespace() == Some(WSDL_2) {
        return Err(ImportError::NewWsdl);
    }
    if !root.has_tag_name((WSDL, "definitions")) {
        return Err(ImportError::Unknown);
    }
    let mut schemas = Schemas::default();
    for (document, source) in documents.iter().zip(sources) {
        let nodes = document.descendants();
        for schema in nodes.filter(|node| node.has_tag_name((SCHEMA, "schema"))) {
            schemas.add(schema, source.adopted.as_deref());
        }
    }
    let service = Service::new(&documents, &schemas);
    let (ports, others) = service.ports();
    let base_url = ports
        .iter()
        .find_map(service::Port::server)
        .unwrap_or_else(|| NO_SERVER.to_owned());
    let mut folders: Vec<(String, String, Vec<Item>)> = ports
        .iter()
        .map(|port| {
            let requests = service.requests(port, &base_url);
            let items = requests.into_iter().map(Item::Request).collect();
            (port.name.clone(), port.docs.clone(), items)
        })
        .filter(|(_, _, items): &(_, _, Vec<Item>)| !items.is_empty())
        .collect();
    if folders.is_empty() {
        return Err(ImportError::NoSoap);
    }
    let items = if folders.len() == 1 {
        folders.remove(0).2
    } else {
        let folders = folders.into_iter();
        folders
            .map(|(name, docs, items)| Item::Folder(folder(name, docs, items)))
            .collect()
    };
    let (name, docs) = service.title();
    let name = name.unwrap_or_else(|| UNNAMED.to_owned());
    let missing = missing_files(&documents, sources).into_iter();
    let mut skipped: Vec<_> = missing
        .map(SkippedKind::OtherFile)
        .chain(others.into_iter().map(SkippedKind::RequestKind))
        .collect();
    if needs_ws_security(&documents) {
        skipped.push(SkippedKind::Auth(WS_SECURITY.to_owned()));
    }
    Ok(Imported {
        contract: crate::contract::Contract::default(),
        skipped: skipped
            .into_iter()
            .map(|what| Skipped {
                item: name.clone(),
                what,
            })
            .collect(),
        collection: Collection {
            id: ItemId::new(),
            name,
            items,
            variables: vec![Variable::plain(BASE_URL, base_url)],
            auth: Auth::Inherit,
            certificate_check: CertificateCheck::Inherit,
            transport: TransportSettings::default(),
            scripts: Scripts::default(),
            docs,
        },
        environments: Vec::new(),
    })
}

fn folder(name: String, docs: String, items: Vec<Item>) -> Folder {
    Folder {
        id: ItemId::new(),
        name,
        items,
        variables: Vec::new(),
        auth: Auth::Inherit,
        certificate_check: CertificateCheck::Inherit,
        transport: TransportSettings::default(),
        scripts: Scripts::default(),
        docs,
    }
}

/// Files referred to that were not read, as written.
fn missing_files(documents: &[Document<'_>], sources: &[Source]) -> Vec<String> {
    let mut missing = Vec::new();
    for (document, source) in documents.iter().zip(sources) {
        for reference in references_in(document, None) {
            let url = source.location.join(&reference.file).ok();
            let read = url.is_some_and(|url| sources.iter().any(|source| source.location == url));
            if !read && !missing.contains(&reference.file) {
                missing.push(reference.file);
            }
        }
    }
    missing
}

fn needs_ws_security(documents: &[Document<'_>]) -> bool {
    let mut nodes = documents.iter().flat_map(Document::descendants);
    nodes.any(|node| {
        let namespace = node.tag_name().namespace();
        namespace.is_some_and(|namespace| namespace.contains(SECURITY_POLICY))
    })
}

/// The name `text` (`prefix:name`) stands for at `node`. Without a prefix
/// and default namespace it is in `own`.
fn resolve(node: Node<'_, '_>, text: &str, own: Option<&str>) -> Name {
    let text = text.trim();
    let (prefix, name) = match text.split_once(':') {
        Some((prefix, name)) => (Some(prefix), name),
        None => (None, text),
    };
    let namespace = node.lookup_namespace_uri(prefix).or(own);
    (namespace.unwrap_or_default().to_owned(), name.to_owned())
}

fn elements<'a>(node: Node<'a, 'a>) -> impl Iterator<Item = Node<'a, 'a>> {
    node.children().filter(Node::is_element)
}

/// All text in `node`, without the indentation of the file.
fn text_of(node: Node<'_, '_>) -> String {
    let text: String = node
        .descendants()
        .filter(Node::is_text)
        .filter_map(|node| node.text())
        .collect();
    let lines: Vec<_> = text.trim().lines().map(str::trim).collect();
    lines.join("\n")
}

/// `text` as content of an element or attribute.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
#[path = "../tests/wsdl.rs"]
mod tests;
