//! Ports of a service and their operations as requests.

use cdog_domain::collection::{Body, Request};
use cdog_domain::example::ResponseExample;
use cdog_domain::protocol::{HttpMethod, StatusCode};
use roxmltree::{Document, Node};
use url::Url;

use super::sample::Sample;
use super::schema::Schemas;
use super::soap::Version;
use super::{BASE_URL, NO_SERVER, Name, WSDL, elements, resolve, text_of};
use crate::table::table;

/// Depth of what is in the envelope's header and body.
const CONTENT: usize = 2;
/// The style where the operation itself is the outermost element.
const RPC: &str = "rpc";

/// The `definitions` of all files.
pub(super) struct Service<'s, 'a> {
    roots: Vec<Node<'a, 'a>>,
    schemas: &'s Schemas<'a>,
}

/// An address operations can be called at.
pub(super) struct Port<'a> {
    pub name: String,
    pub docs: String,
    address: Option<Url>,
    version: Version,
    binding: Node<'a, 'a>,
}

/// A message as it is sent.
struct Message {
    envelope: String,
    /// Its fields, for the docs.
    fields: String,
}

impl Port<'_> {
    /// Scheme, host and port of the address.
    pub(super) fn server(&self) -> Option<String> {
        self.address.as_ref().map(server_of)
    }
}

impl<'s, 'a> Service<'s, 'a> {
    pub(super) fn new(documents: &'a [Document<'a>], schemas: &'s Schemas<'a>) -> Self {
        let roots = documents.iter().map(Document::root_element);
        Self {
            roots: roots
                .filter(|root| root.has_tag_name((WSDL, "definitions")))
                .collect(),
            schemas,
        }
    }

    /// Name and documentation of the first service, or of the description.
    pub(super) fn title(&self) -> (Option<String>, String) {
        let services = self.all("service");
        let named = services.chain(self.roots.iter().copied());
        let named = named.filter_map(|node| Some((node.attribute("name")?.to_owned(), docs(node))));
        let mut named = named.collect::<Vec<_>>().into_iter();
        named
            .next()
            .map_or_else(Default::default, |(name, docs)| (Some(name), docs))
    }

    /// The ports for SOAP over HTTP, and the names of the others. Without a
    /// service every binding counts as one.
    pub(super) fn ports(&self) -> (Vec<Port<'a>>, Vec<String>) {
        let mut found = Vec::new();
        let mut others = Vec::new();
        let ports = self
            .all("service")
            .flat_map(|service| elements(service).filter(|node| node.has_tag_name((WSDL, "port"))));
        for port in ports {
            let name = port.attribute("name").unwrap_or_default().to_owned();
            let binding = port.attribute("binding");
            let binding =
                binding.and_then(|binding| self.find("binding", &resolve(port, binding, None)));
            let written = elements(port).find_map(|node| node.attribute("location"));
            match binding.and_then(|binding| usable(binding, name.clone(), written)) {
                Some(found_port) => found.push(Port {
                    docs: docs(port),
                    ..found_port
                }),
                None => others.push(name),
            }
        }
        if found.is_empty() && others.is_empty() {
            found.extend(self.all("binding").filter_map(|binding| {
                let name = binding.attribute("name").unwrap_or_default();
                usable(binding, name.to_owned(), None)
            }));
        }
        (found, others)
    }

    /// The operations of `port`; addresses at `base_url` use the variable.
    pub(super) fn requests(&self, port: &Port<'a>, base_url: &str) -> Vec<Request> {
        let url = match &port.address {
            None => format!("{{{{{BASE_URL}}}}}"),
            Some(address) if server_of(address) == base_url => {
                let path = &address[url::Position::BeforePath..];
                format!("{{{{{BASE_URL}}}}}{path}")
            }
            Some(address) => address.to_string(),
        };
        let kind = port.binding.attribute("type");
        let kind = kind.and_then(|kind| self.find("portType", &resolve(port.binding, kind, None)));
        elements(port.binding)
            .filter(|node| node.has_tag_name((WSDL, "operation")))
            .filter_map(|bound| {
                let operation = matching(kind?, bound)?;
                Some(self.request(port, bound, operation, &url))
            })
            .collect()
    }

    fn request(
        &self,
        port: &Port<'a>,
        bound: Node<'a, 'a>,
        operation: Node<'a, 'a>,
        url: &str,
    ) -> Request {
        let name = bound.attribute("name").unwrap_or_default();
        let details = extension(bound, port.version, "operation");
        let action = details.and_then(|details| details.attribute("soapAction"));
        let input = self.message(port, bound, operation, "input");
        let output = self.message(port, bound, operation, "output");
        let mut docs = vec![docs(operation)];
        let mut request = Request::new(name);
        request.method = HttpMethod::Post;
        url.clone_into(&mut request.url);
        request.headers = port.version.request_headers(action.unwrap_or_default());
        if let Some(input) = input {
            docs.push(titled("**Fields**", &input.fields));
            request.body = Body::Text(input.envelope);
        }
        if let Some(output) = output {
            docs.push(titled("**Response**", &output.fields));
            request.examples = vec![ResponseExample {
                name: "OK".to_owned(),
                status: StatusCode::OK,
                headers: vec![port.version.response_header()],
                body: output.envelope,
            }];
        }
        let faults: Vec<_> = children(operation, "fault")
            .filter_map(|fault| fault.attribute("name"))
            .map(|fault| format!("`{fault}`"))
            .collect();
        if !faults.is_empty() {
            docs.push(format!("**Faults:** {}", faults.join(", ")));
        }
        docs.retain(|part| !part.is_empty());
        request.docs = docs.join("\n\n");
        request
    }

    /// The message for `direction` (`input` or `output`) of an operation.
    fn message(
        &self,
        port: &Port<'a>,
        bound: Node<'a, 'a>,
        operation: Node<'a, 'a>,
        direction: &str,
    ) -> Option<Message> {
        let used = children(operation, direction).next()?;
        let name = resolve(used, used.attribute("message")?, None);
        let message = self.find("message", &name)?;
        let binding = children(bound, direction).next();
        let body = binding.and_then(|binding| extension(binding, port.version, "body"));
        let mut sample = Sample::new(self.schemas);
        let header = binding.map_or_else(String::new, |binding| {
            self.headers(binding, port.version, &mut sample)
        });
        let listed = body.and_then(|body| body.attribute("parts"));
        let parts = children(message, "part").filter(|part| {
            let name = part.attribute("name").unwrap_or_default();
            listed.is_none_or(|listed| listed.split_whitespace().any(|listed| listed == name))
        });
        let style = extension(bound, port.version, "operation")
            .and_then(|operation| operation.attribute("style"))
            .or_else(|| extension(port.binding, port.version, "binding")?.attribute("style"));
        let content = if style == Some(RPC) {
            let mut name = operation.attribute("name").unwrap_or_default().to_owned();
            if direction == "output" {
                name += "Response";
            }
            let namespace = body.and_then(|body| body.attribute("namespace"));
            let namespace = namespace.unwrap_or_default().to_owned();
            let wrapper = sample.qualified(&(namespace, name));
            let parts: String = parts
                .map(|part| written(part, &mut sample, CONTENT + 1))
                .collect();
            format!("    <{wrapper}>\n{parts}    </{wrapper}>\n")
        } else {
            parts
                .map(|part| written(part, &mut sample, CONTENT))
                .collect()
        };
        let namespaces = sample.namespaces();
        Some(Message {
            envelope: port
                .version
                .wrap(&header, &content, namespaces, sample.instance),
            fields: table("", "Field", &sample.rows),
        })
    }

    /// What a message has in the envelope's header.
    fn headers(
        &self,
        binding: Node<'a, 'a>,
        version: Version,
        sample: &mut Sample<'s, 'a>,
    ) -> String {
        let headers = elements(binding)
            .filter(|node| node.has_tag_name((version.binding(), "header")))
            .filter_map(|header| {
                let message = resolve(header, header.attribute("message")?, None);
                let part = header.attribute("part");
                children(self.find("message", &message)?, "part")
                    .find(|node| node.attribute("name") == part)
            });
        headers.map(|part| written(part, sample, CONTENT)).collect()
    }

    fn all(&self, kind: &'static str) -> impl Iterator<Item = Node<'a, 'a>> {
        self.roots
            .iter()
            .flat_map(move |root| children(*root, kind))
    }

    fn find(&self, kind: &'static str, (namespace, name): &Name) -> Option<Node<'a, 'a>> {
        self.all(kind).find(|node| {
            let root = node.parent_element();
            let own = root.and_then(|root| root.attribute("targetNamespace"));
            own.unwrap_or_default() == namespace && node.attribute("name") == Some(name)
        })
    }
}

/// The port for `binding`, if it is SOAP over HTTP.
fn usable<'a>(binding: Node<'a, 'a>, name: String, address: Option<&str>) -> Option<Port<'a>> {
    let version = elements(binding).find_map(|node| {
        let tag = node.tag_name();
        Version::of_binding(tag.namespace()?).filter(|_| tag.name() == "binding")
    })?;
    let address = match address.map(str::trim).filter(|address| !address.is_empty()) {
        Some(address) => {
            let address = Url::parse(NO_SERVER).ok()?.join(address).ok()?;
            Some(address).filter(|address| ["http", "https"].contains(&address.scheme()))?
        }
        None => {
            return Some(Port {
                name,
                docs: String::new(),
                address: None,
                version,
                binding,
            });
        }
    };
    Some(Port {
        name,
        docs: String::new(),
        address: Some(address),
        version,
        binding,
    })
}

/// The operation of `kind` that `bound` is about. Several may have the same
/// name; then the input's name tells them apart.
fn matching<'a>(kind: Node<'a, 'a>, bound: Node<'a, 'a>) -> Option<Node<'a, 'a>> {
    let input = |node| children(node, "input").next()?.attribute("name");
    let mut same: Vec<_> = children(kind, "operation")
        .filter(|operation| operation.attribute("name") == bound.attribute("name"))
        .collect();
    let index = same
        .iter()
        .position(|operation| input(*operation) == input(bound));
    (!same.is_empty()).then(|| same.swap_remove(index.unwrap_or(0)))
}

/// A part of a message: an element of a schema, or a value of a type.
fn written(part: Node<'_, '_>, sample: &mut Sample<'_, '_>, depth: usize) -> String {
    if let Some(element) = part.attribute("element") {
        return sample.global(&resolve(part, element, None), depth);
    }
    let name = part.attribute("name").unwrap_or_default();
    let kind = resolve(part, part.attribute("type").unwrap_or_default(), None);
    sample.part(name, kind, depth)
}

/// The SOAP details `name` of a part of a binding.
fn extension<'a>(node: Node<'a, 'a>, version: Version, name: &str) -> Option<Node<'a, 'a>> {
    elements(node).find(|child| child.has_tag_name((version.binding(), name)))
}

fn children<'a>(node: Node<'a, 'a>, name: &str) -> impl Iterator<Item = Node<'a, 'a>> {
    elements(node).filter(move |child| child.has_tag_name((WSDL, name)))
}

fn docs(node: Node<'_, '_>) -> String {
    elements(node)
        .find(|child| child.has_tag_name((WSDL, "documentation")))
        .map_or_default(text_of)
}

fn server_of(address: &Url) -> String {
    address[..url::Position::BeforePath].to_owned()
}

fn titled(title: &str, table: &str) -> String {
    let table = table.trim_start();
    if table.is_empty() {
        String::new()
    } else {
        format!("{title}\n\n{table}")
    }
}
