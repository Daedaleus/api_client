//! Example messages: the XML a schema asks for, filled with example values,
//! and the same as rows for the docs.

use super::schema::{Declared, Schemas, Type};
use super::{Name, escaped};
use crate::table::Row;

/// Types may contain themselves in many places; a message stays readable.
const MAX_ELEMENTS: usize = 1000;
/// How deep types may be nested.
const MAX_NESTED: usize = 40;
/// Ends groups that multiply without elements.
const MAX_STEPS: usize = 100_000;
const INDENT: &str = "  ";

/// Writes the elements of one message.
pub(super) struct Sample<'s, 'a> {
    schemas: &'s Schemas<'a>,
    /// Every namespace used so far; the position makes the prefix.
    namespaces: Vec<String>,
    /// `xsi:type` is used.
    pub instance: bool,
    pub rows: Vec<Row>,
    /// Types and groups being written, to notice those that contain themselves.
    open: Vec<Declared<'a>>,
    written: usize,
    steps: usize,
}

/// Where an element is.
#[derive(Clone, Copy)]
struct Place<'p> {
    depth: usize,
    /// Names of the elements around it, for the docs.
    path: &'p str,
    /// Something around it can be left out or has alternatives.
    optional: bool,
}

/// An element to write.
struct Element<'a> {
    name: String,
    kind: Type<'a>,
    /// A value the schema suggests.
    value: Option<&'a str>,
}

impl<'s, 'a> Sample<'s, 'a> {
    pub(super) fn new(schemas: &'s Schemas<'a>) -> Self {
        Self {
            schemas,
            namespaces: Vec::new(),
            instance: false,
            rows: Vec::new(),
            open: Vec::new(),
            written: 0,
            steps: 0,
        }
    }

    /// The namespaces with their prefixes.
    pub(super) fn namespaces(&self) -> impl Iterator<Item = (String, String)> {
        let named = self.namespaces.iter().enumerate();
        named.map(|(index, namespace)| (prefix(index), namespace.clone()))
    }

    /// The element `name` of a schema.
    pub(super) fn global(&mut self, name: &Name, depth: usize) -> String {
        let Some(declared) = self.schemas.find("element", name.clone()) else {
            // Its schema is missing, which is pointed out.
            let name = self.qualified(name);
            return format!("{}<{name}/>\n", INDENT.repeat(depth));
        };
        let place = Place {
            depth,
            path: "",
            optional: false,
        };
        self.element(declared, place)
    }

    /// An element `name` without namespace around a value of the type `kind`
    /// (parts of the RPC style).
    pub(super) fn part(&mut self, name: &str, kind: Name, depth: usize) -> String {
        let kind = self.schemas.type_named(kind);
        self.rows.push(self.row(name, &kind));
        let element = Element {
            name: name.to_owned(),
            kind,
            value: None,
        };
        let place = Place {
            depth,
            path: name,
            optional: false,
        };
        self.write(&element, place)
    }

    /// `name` with its prefix.
    pub(super) fn qualified(&mut self, name: &Name) -> String {
        let (namespace, name) = name;
        if namespace.is_empty() {
            return name.clone();
        }
        let known = self.namespaces.iter().position(|known| known == namespace);
        let index = known.unwrap_or_else(|| {
            self.namespaces.push(namespace.clone());
            self.namespaces.len() - 1
        });
        format!("{}:{name}", prefix(index))
    }

    fn element(&mut self, particle: Declared<'a>, place: Place<'_>) -> String {
        let Some(declared) = self.schemas.target(particle) else {
            return String::new();
        };
        let Some(name) = declared.attribute("name") else {
            return String::new();
        };
        let kind = self.schemas.type_of(declared);
        let optional = particle.is_optional();
        let repeats = matches!(&kind, Type::Defined(kind) if self.open.contains(kind));
        if self.written >= MAX_ELEMENTS || (repeats && (optional || place.optional)) {
            return String::new();
        }
        self.written += 1;
        let path = joined(place.path, name);
        let mut row = self.row(path.trim_end_matches('/'), &kind);
        if particle.is_list() {
            row.kind = format!("{} (list)", row.kind);
        }
        row.required = !optional && !place.optional;
        row.description = declared.docs();
        // The element a message consists of says nothing on its own.
        if !place.path.is_empty() || !matches!(kind, Type::Defined(_)) {
            self.rows.push(row);
        }
        let namespace = if declared.is_qualified() {
            declared.namespace
        } else {
            ""
        };
        let element = Element {
            name: self.qualified(&(namespace.to_owned(), name.to_owned())),
            kind,
            value: declared
                .attribute("fixed")
                .or(declared.attribute("default")),
        };
        // Within an optional element the others are needed if it is there.
        let place = Place {
            path: &path,
            optional: false,
            ..place
        };
        self.write(&element, place)
    }

    fn write(&mut self, element: &Element<'a>, place: Place<'_>) -> String {
        let name = &element.name;
        let mut attributes = String::new();
        let mut content = String::new();
        let mut text = String::new();
        match &element.kind {
            Type::Defined(kind) if kind.is("complexType") => {
                let mut kind = *kind;
                if kind.attribute("abstract") == Some("true")
                    && let Some((name, concrete)) = self.schemas.stand_in(kind)
                {
                    let name = self.qualified(name);
                    attributes = format!(" xsi:type=\"{name}\"");
                    self.instance = true;
                    kind = *concrete;
                }
                if self.may_open(kind) {
                    self.open.push(kind);
                    attributes += &self.attributes(kind, place.path);
                    let inner = Place {
                        depth: place.depth + 1,
                        ..place
                    };
                    content = self.content(kind, inner);
                    self.open.pop();
                }
                if kind.child("simpleContent").is_some() {
                    text = self.schemas.example(&element.kind);
                }
            }
            kind => text = self.schemas.example(kind),
        }
        if let Some(value) = element.value {
            value.clone_into(&mut text);
        }
        let indent = INDENT.repeat(place.depth);
        if !content.is_empty() {
            return format!("{indent}<{name}{attributes}>\n{content}{indent}</{name}>\n");
        }
        if text.is_empty() {
            return format!("{indent}<{name}{attributes}/>\n");
        }
        format!("{indent}<{name}{attributes}>{}</{name}>\n", escaped(&text))
    }

    /// The child elements of a complex type, those of its base first.
    fn content(&mut self, kind: Declared<'a>, place: Place<'_>) -> String {
        let Some(part) = kind.derivation() else {
            return self.particles(kind, place);
        };
        let mut content = String::new();
        if let Some(base) = self.base(part) {
            self.open.push(base);
            content = self.content(base, place);
            self.open.pop();
        }
        content + &self.particles(part, place)
    }

    /// The complex type `part` extends. (A restriction repeats what it keeps.)
    fn base(&self, part: Declared<'a>) -> Option<Declared<'a>> {
        let name = part.name_in("base").filter(|_| part.is("extension"))?;
        let base = self.schemas.find("complexType", name)?;
        self.may_open(base).then_some(base)
    }

    fn particles(&mut self, group: Declared<'a>, place: Place<'_>) -> String {
        let children = group.children();
        children.map(|child| self.particle(child, place)).collect()
    }

    fn particle(&mut self, particle: Declared<'a>, place: Place<'_>) -> String {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return String::new();
        }
        let around = Place {
            optional: place.optional || particle.is_optional(),
            ..place
        };
        match particle.node.tag_name().name() {
            "element" => self.element(particle, place),
            "sequence" | "all" => self.particles(particle, around),
            "choice" => {
                let around = Place {
                    optional: true,
                    ..around
                };
                let alternatives: Vec<_> = particle
                    .children()
                    .map(|child| self.particle(child, around))
                    .collect();
                // The others are in the docs only.
                let mut written = alternatives.into_iter().filter(|text| !text.is_empty());
                written.next().unwrap_or_default()
            }
            "group" => match self.schemas.target(particle) {
                Some(target) if self.may_open(target) => {
                    self.open.push(target);
                    let written = self.particles(target, around);
                    self.open.pop();
                    written
                }
                _ => String::new(),
            },
            _ => String::new(),
        }
    }

    fn may_open(&self, declared: Declared<'a>) -> bool {
        self.open.len() < MAX_NESTED && !self.open.contains(&declared)
    }

    /// The attributes a type needs; the others are in the docs only.
    fn attributes(&mut self, kind: Declared<'a>, path: &str) -> String {
        let mut written = String::new();
        let part = kind.derivation();
        if let Some(base) = part.and_then(|part| self.base(part)) {
            self.open.push(base);
            written = self.attributes(base, path);
            self.open.pop();
        }
        for child in part.unwrap_or(kind).children() {
            self.steps += 1;
            if self.steps > MAX_STEPS {
                break;
            }
            if child.is("attributeGroup") {
                if let Some(target) = self.schemas.target(child)
                    && self.may_open(target)
                {
                    self.open.push(target);
                    written += &self.attributes(target, path);
                    self.open.pop();
                }
            } else if child.is("attribute") && child.attribute("use") != Some("prohibited") {
                written += &self.attribute(child, path);
            }
        }
        written
    }

    fn attribute(&mut self, used: Declared<'a>, path: &str) -> String {
        let Some(declared) = self.schemas.target(used) else {
            return String::new();
        };
        let Some(name) = declared.attribute("name") else {
            return String::new();
        };
        let kind = self.schemas.type_of(declared);
        let mut row = self.row(&joined(path, &format!("@{name}")), &kind);
        row.required = used.attribute("use") == Some("required");
        row.description = declared.docs();
        let required = row.required;
        self.rows.push(row);
        if !required {
            return String::new();
        }
        let namespace = if declared.is_qualified() {
            declared.namespace
        } else {
            ""
        };
        let name = self.qualified(&(namespace.to_owned(), name.to_owned()));
        let value = declared
            .attribute("fixed")
            .or(declared.attribute("default"));
        let value = value.map_or_else(|| self.schemas.example(&kind), str::to_owned);
        format!(" {name}=\"{}\"", escaped(&value))
    }

    fn row(&self, name: &str, kind: &Type<'a>) -> Row {
        let allowed = self.schemas.allowed(kind);
        let values: Vec<_> = allowed.iter().map(|value| format!("`{value}`")).collect();
        Row {
            name: name.to_owned(),
            kind: match kind {
                Type::BuiltIn(name) => name.clone(),
                Type::Defined(kind) => kind.attribute("name").unwrap_or_default().to_owned(),
                Type::Any => String::new(),
            },
            values: values.join(", "),
            ..Row::default()
        }
    }
}

fn prefix(index: usize) -> String {
    match index {
        0 => "ns".to_owned(),
        index => format!("ns{}", index + 1),
    }
}

/// `name` within `path`. The outermost element ends with a slash and is left
/// out of the paths of the others.
fn joined(path: &str, name: &str) -> String {
    match path.split_once('/') {
        None if path.is_empty() => format!("{name}/"),
        Some((_, "")) => name.to_owned(),
        _ => format!("{path}/{name}"),
    }
}
