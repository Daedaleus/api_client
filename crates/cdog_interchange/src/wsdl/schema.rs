//! The XML schemas of a description: finding declarations by their name.

use std::collections::HashMap;

use roxmltree::Node;

use super::{Name, SCHEMA, elements, resolve, soap};

/// Following types that refer to each other ends here.
const MAX_STEPS: usize = 20;

/// Something declared in a schema.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Declared<'a> {
    pub node: Node<'a, 'a>,
    /// Namespace of its schema (one that is included takes on that of the
    /// schema including it).
    pub namespace: &'a str,
}

/// What kind of value an element or attribute has.
#[derive(Clone)]
pub(super) enum Type<'a> {
    /// A type of XML Schema itself, e.g. `dateTime`.
    BuiltIn(String),
    Defined(Declared<'a>),
    /// Anything, or a type that is not in the description.
    Any,
}

/// All schemas, by kind (`element`, `complexType` …) and name.
#[derive(Default)]
pub(super) struct Schemas<'a> {
    declared: HashMap<(&'a str, Name), Declared<'a>>,
    /// In the order of the description.
    complex_types: Vec<(Name, Declared<'a>)>,
}

impl<'a> Declared<'a> {
    pub(super) fn child(self, name: &str) -> Option<Self> {
        self.children().find(|child| child.is(name))
    }

    /// The parts of it that belong to XML Schema.
    pub(super) fn children(self) -> impl Iterator<Item = Self> {
        elements(self.node)
            .filter(|node| node.tag_name().namespace() == Some(SCHEMA))
            .map(move |node| Self { node, ..self })
    }

    pub(super) fn is(self, name: &str) -> bool {
        self.node.tag_name().name() == name
    }

    pub(super) fn attribute(self, name: &str) -> Option<&'a str> {
        self.node.attribute(name)
    }

    /// The name in the attribute `attribute`.
    pub(super) fn name_in(self, attribute: &str) -> Option<Name> {
        let text = self.attribute(attribute)?;
        Some(resolve(self.node, text, Some(self.namespace)))
    }

    /// Whether `minOccurs` allows leaving it out.
    pub(super) fn is_optional(self) -> bool {
        self.attribute("minOccurs") == Some("0")
    }

    pub(super) fn is_list(self) -> bool {
        self.attribute("maxOccurs")
            .is_some_and(|most| !["0", "1"].contains(&most))
    }

    /// Whether its name is written with the namespace: always for those
    /// directly in the schema, else as the schema says.
    pub(super) fn is_qualified(self) -> bool {
        let Some(schema) = self
            .node
            .ancestors()
            .find(|node| node.has_tag_name((SCHEMA, "schema")))
        else {
            return false;
        };
        let default = if self.is("attribute") {
            "attributeFormDefault"
        } else {
            "elementFormDefault"
        };
        self.node.parent() == Some(schema)
            || self.attribute("form").or(schema.attribute(default)) == Some("qualified")
    }

    pub(super) fn docs(self) -> String {
        self.child("annotation")
            .and_then(|annotation| annotation.child("documentation"))
            .map_or_default(|docs| super::text_of(docs.node))
    }

    /// The type a derived one is based on, and the part with what it adds.
    pub(super) fn derivation(self) -> Option<Self> {
        let content = ["complexContent", "simpleContent"]
            .into_iter()
            .find_map(|name| self.child(name))
            .unwrap_or(self);
        ["extension", "restriction"]
            .into_iter()
            .find_map(|name| content.child(name))
    }
}

impl<'a> Schemas<'a> {
    pub(super) fn add(&mut self, schema: Node<'a, 'a>, adopted: Option<&'a str>) {
        let namespace = schema
            .attribute("targetNamespace")
            .or(adopted)
            .unwrap_or_default();
        for node in elements(schema) {
            let Some(name) = node.attribute("name") else {
                continue;
            };
            let name = (namespace.to_owned(), name.to_owned());
            let declared = Declared { node, namespace };
            if declared.is("complexType") {
                self.complex_types.push((name.clone(), declared));
            }
            self.declared
                .entry((node.tag_name().name(), name))
                .or_insert(declared);
        }
    }

    pub(super) fn find(&self, kind: &'a str, name: Name) -> Option<Declared<'a>> {
        self.declared.get(&(kind, name)).copied()
    }

    /// What `declared` refers to with `ref`, else itself.
    pub(super) fn target(&self, declared: Declared<'a>) -> Option<Declared<'a>> {
        match declared.name_in("ref") {
            Some(name) => self.find(declared.node.tag_name().name(), name),
            None => Some(declared),
        }
    }

    /// The type of an element or attribute.
    pub(super) fn type_of(&self, declared: Declared<'a>) -> Type<'a> {
        if let Some(name) = declared.name_in("type") {
            return self.type_named(name);
        }
        ["complexType", "simpleType"]
            .into_iter()
            .find_map(|kind| declared.child(kind))
            .map_or(Type::Any, Type::Defined)
    }

    pub(super) fn type_named(&self, name: Name) -> Type<'a> {
        if [SCHEMA, soap::ENCODING].contains(&name.0.as_str()) {
            return match name.1.as_str() {
                "anyType" | "Array" => Type::Any,
                _ => Type::BuiltIn(name.1),
            };
        }
        self.find("complexType", name.clone())
            .or_else(|| self.find("simpleType", name))
            .map_or(Type::Any, Type::Defined)
    }

    /// The first type that can stand in for the abstract type `base`.
    pub(super) fn stand_in(&self, base: Declared<'a>) -> Option<&(Name, Declared<'a>)> {
        self.complex_types.iter().find(|(_, candidate)| {
            candidate.attribute("abstract") != Some("true") && self.derives_from(*candidate, base)
        })
    }

    fn derives_from(&self, candidate: Declared<'a>, base: Declared<'a>) -> bool {
        let mut current = candidate;
        for _ in 0..MAX_STEPS {
            let parent = current.derivation().and_then(|part| part.name_in("base"));
            match parent.map(|name| self.type_named(name)) {
                Some(Type::Defined(parent)) if parent == base => return true,
                Some(Type::Defined(parent)) => current = parent,
                _ => return false,
            }
        }
        false
    }

    /// The values a simple type allows; empty if it does not list them.
    pub(super) fn allowed(&self, kind: &Type<'a>) -> Vec<&'a str> {
        let mut current = kind.clone();
        for _ in 0..MAX_STEPS {
            let Type::Defined(declared) = current else {
                break;
            };
            let Some(part) = declared.derivation() else {
                break;
            };
            let values: Vec<_> = part
                .children()
                .filter(|child| child.is("enumeration"))
                .filter_map(|child| child.attribute("value"))
                .collect();
            if !values.is_empty() {
                return values;
            }
            current = self.base_of(part);
        }
        Vec::new()
    }

    /// An example value of a type without child elements.
    pub(super) fn example(&self, kind: &Type<'a>) -> String {
        if let Some(value) = self.allowed(kind).first() {
            return (*value).to_owned();
        }
        let mut current = kind.clone();
        let mut limits = Limits::default();
        for _ in 0..MAX_STEPS {
            current = match current {
                Type::BuiltIn(name) => return limits.applied_to(built_in(&name)),
                Type::Any => break,
                Type::Defined(declared) => match declared.derivation() {
                    Some(part) => {
                        limits.narrow(part);
                        self.base_of(part)
                    }
                    None => self.member_of(declared),
                },
            };
        }
        String::new()
    }

    fn base_of(&self, part: Declared<'a>) -> Type<'a> {
        match part.name_in("base") {
            Some(name) => self.type_named(name),
            None => part.child("simpleType").map_or(Type::Any, Type::Defined),
        }
    }

    /// The type of an entry of a list, or the first of a union.
    fn member_of(&self, declared: Declared<'a>) -> Type<'a> {
        let Some(part) = declared.child("list").or_else(|| declared.child("union")) else {
            return Type::Any;
        };
        let named = part.attribute("itemType").or_else(|| {
            let members = part.attribute("memberTypes")?;
            members.split_whitespace().next()
        });
        match named {
            Some(name) => self.type_named(resolve(part.node, name, Some(part.namespace))),
            None => part.child("simpleType").map_or(Type::Any, Type::Defined),
        }
    }
}

/// What restrictions ask of a value, as far as an example can follow it.
#[derive(Default)]
struct Limits<'a> {
    is_guid: bool,
    /// The smallest number.
    least: Option<&'a str>,
    shortest: Option<usize>,
    longest: Option<usize>,
}

impl<'a> Limits<'a> {
    /// Adds the restrictions in `part`; those added before are stricter.
    fn narrow(&mut self, part: Declared<'a>) {
        for facet in part.children() {
            let Some(value) = facet.attribute("value") else {
                continue;
            };
            let length = || value.parse().ok();
            if facet.is("pattern") {
                // .NET describes its GUIDs by their pattern.
                self.is_guid |= value.contains("{8}-") && value.ends_with("{12}");
            } else if facet.is("minInclusive") {
                self.least = self.least.or(Some(value));
            } else if facet.is("minLength") {
                self.shortest = self.shortest.or_else(length);
            } else if facet.is("maxLength") {
                self.longest = self.longest.or_else(length);
            } else if facet.is("length") {
                self.shortest = self.shortest.or_else(length);
                self.longest = self.longest.or_else(length);
            }
        }
    }

    /// `value` changed so that it is allowed.
    fn applied_to(&self, value: &str) -> String {
        if self.is_guid {
            return EXAMPLE_GUID.to_owned();
        }
        if let (Some(least), Ok(number)) = (self.least, value.parse::<f64>()) {
            let is_less = least.parse::<f64>().is_ok_and(|least| number < least);
            return if is_less { least } else { value }.to_owned();
        }
        if value != EXAMPLE_TEXT {
            return value.to_owned();
        }
        let shortest = self.shortest.unwrap_or(0).min(MAX_EXAMPLE_LENGTH);
        let longest = self.longest.unwrap_or(usize::MAX);
        let length = value.len().max(shortest).min(longest);
        value.chars().cycle().take(length).collect()
    }
}

/// An example value of a type of XML Schema itself.
fn built_in(name: &str) -> &'static str {
    match name {
        "boolean" => "false",
        "decimal" | "integer" | "int" | "long" | "short" | "byte" | "float" | "double"
        | "nonNegativeInteger" | "nonPositiveInteger" | "unsignedLong" | "unsignedInt"
        | "unsignedShort" | "unsignedByte" => "0",
        "positiveInteger" => "1",
        "negativeInteger" => "-1",
        "dateTime" => "2024-01-01T00:00:00Z",
        "date" => "2024-01-01",
        "time" => "00:00:00Z",
        "duration" => "PT0S",
        "gYear" => "2024",
        "gYearMonth" => "2024-01",
        "gMonth" => "--01",
        "gMonthDay" => "--01-01",
        "gDay" => "---01",
        "base64Binary" | "hexBinary" => "",
        "anyURI" => "https://example.com",
        "language" => "en",
        _ => EXAMPLE_TEXT,
    }
}

const EXAMPLE_TEXT: &str = "string";
const EXAMPLE_GUID: &str = "00000000-0000-0000-0000-000000000000";
/// Longer texts are no help as an example.
const MAX_EXAMPLE_LENGTH: usize = 1000;
