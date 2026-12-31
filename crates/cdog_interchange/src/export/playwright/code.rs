//! TypeScript for the parts of a request: variables (secrets read from the
//! process environment), scripts, auth, headers and bodies.

use std::fmt::Write as _;

use cdog_domain::auth::{Auth, KeyPlacement};
use cdog_domain::collection::{Body, Request};
use cdog_domain::environment::Variable;
use cdog_domain::protocol::media_type;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

use crate::import::{Skipped, SkippedKind};

/// `text` as a TypeScript string literal (JSON escapes are valid there).
pub(super) fn literal(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| String::from("\"\""))
}

/// The environment variable a secret is read from: `apiToken` →
/// `API_TOKEN`, `api-key` → `API_KEY`.
pub(super) fn env_name(variable: &str) -> String {
    let mut name = String::new();
    let mut previous_lower = false;
    for c in variable.chars() {
        if c.is_ascii_alphanumeric() {
            if c.is_ascii_uppercase() && previous_lower {
                name.push('_');
            }
            previous_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
            name.push(c.to_ascii_uppercase());
        } else {
            if !name.ends_with('_') {
                name.push('_');
            }
            previous_lower = false;
        }
    }
    let name = name.trim_matches('_').to_owned();
    match name.chars().next() {
        None => String::from("SECRET"),
        Some(first) if first.is_ascii_digit() => format!("SECRET_{name}"),
        Some(_) => name,
    }
}

/// The secrets met so far, as environment variable names.
#[derive(Default)]
pub(super) struct Secrets {
    names: Vec<String>,
}

impl Secrets {
    /// The usable `variables` as an object literal; secrets read from the
    /// process environment (and reported).
    pub(super) fn layer(
        &mut self,
        item: &str,
        variables: &[Variable],
        left_out: &mut Vec<Skipped>,
    ) -> String {
        let mut entries = Vec::new();
        for variable in variables.iter().filter(|variable| variable.enabled) {
            let value = if variable.secret {
                let name = env_name(&variable.name);
                left_out.push(Skipped {
                    item: item.to_owned(),
                    what: SkippedKind::SecretFromEnvironment {
                        name: variable.name.clone(),
                        variable: name.clone(),
                    },
                });
                let value = format!("process.env.{name} ?? ''");
                if !self.names.contains(&name) {
                    self.names.push(name);
                }
                value
            } else {
                literal(&variable.value)
            };
            entries.push(format!("{}: {value}", literal(&variable.name)));
        }
        if entries.is_empty() {
            String::from("{}")
        } else {
            format!("{{ {} }}", entries.join(", "))
        }
    }

    /// A `.env.example` naming each secret's variable; `None` without
    /// secrets.
    pub(super) fn env_example(&self, collection: &str) -> Option<String> {
        if self.names.is_empty() {
            return None;
        }
        let mut text = format!(
            "# Secrets of the collection \"{collection}\" for its Playwright tests.\n\
             # Copy to .env (never commit it) or set them in CI.\n"
        );
        for name in &self.names {
            let _ = writeln!(text, "{name}=");
        }
        Some(text)
    }
}

/// Scripting APIs of other tools that the Playwright runtime does not have.
const FOREIGN_APIS: [&str; 3] = ["pm", "bru", "insomnia"];

/// Whether `script` uses Postman's, Bruno's or Insomnia's script API
/// (`pm.…`, `bru.…`, `insomnia.…`).
fn uses_foreign_api(script: &str) -> bool {
    FOREIGN_APIS.iter().any(|api| {
        script.match_indices(&format!("{api}.")).any(|(index, _)| {
            script[..index]
                .chars()
                .next_back()
                .is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '$' || c == '.'))
        })
    })
}

/// `text` with every line commented out.
pub(super) fn commented(text: &str) -> String {
    text.lines().fold(String::new(), |mut out, line| {
        let _ = writeln!(out, "// {line}");
        out
    })
}

/// A flow as a function of the runtime's flow API. `None` if it is not valid
/// there: with a syntax error, or an `await` outside its tests, which
/// Playwright cannot wait for. It would break the whole file.
pub(super) fn flow(source: &str) -> Option<String> {
    let function = format!(
        "({{ test, step, send, dataFile, env, cdog, log, console, expect }}: typeof flowApi) => {{\n{}\n}}",
        source.trim_end()
    );
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &function, SourceType::ts()).parse();
    parsed.diagnostics.is_empty().then_some(function)
}

/// A script as a function of the runtime's script API, `null` without one.
/// Scripts for another tool's API stay in the file as a comment (reported).
pub(super) fn script(item: &str, text: &str, left_out: &mut Vec<Skipped>) -> String {
    if text.trim().is_empty() {
        return String::from("null");
    }
    if uses_foreign_api(text) {
        left_out.push(Skipped {
            item: item.to_owned(),
            what: SkippedKind::ForeignScript,
        });
        return format!(
            "null /* uses another tool's script API, left out:\n{}*/",
            commented(text).replace("*/", "* /")
        );
    }
    format!(
        "async ({{ req, res, env, cdog, log, console, test, expect }}) => {{\n{}\n}}",
        text.trim_end()
    )
}

/// The auth kinds the runtime does not send, by name.
pub(super) fn unsupported_auth(auth: &Auth) -> Option<&'static str> {
    match auth {
        Auth::OAuth2(_) => Some("oauth2"),
        Auth::Digest { .. } => Some("digest"),
        Auth::AwsSigV4(_) => Some("awsv4"),
        Auth::Inherit
        | Auth::None
        | Auth::Basic { .. }
        | Auth::Bearer { .. }
        | Auth::ApiKey { .. } => None,
    }
}

/// The auth that applies, as an `Auth` literal (unsupported kinds send
/// none; they are reported where they are set).
pub(super) fn auth(auth: &Auth) -> String {
    match auth {
        Auth::Basic { username, password } => format!(
            "{{ kind: 'basic', username: {}, password: {} }}",
            literal(username),
            literal(password)
        ),
        Auth::Bearer { token } => format!("{{ kind: 'bearer', token: {} }}", literal(token)),
        Auth::ApiKey {
            name,
            value,
            placement,
        } => format!(
            "{{ kind: 'apiKey', name: {}, value: {}, inQuery: {} }}",
            literal(name),
            literal(value),
            *placement == KeyPlacement::Query
        ),
        Auth::Inherit | Auth::None | Auth::OAuth2(_) | Auth::Digest { .. } | Auth::AwsSigV4(_) => {
            String::from("{ kind: 'none' }")
        }
    }
}

/// `[name, value]` pairs.
fn pairs<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    let items: Vec<String> = pairs
        .map(|(name, value)| format!("[{}, {}]", literal(name), literal(value)))
        .collect();
    format!("[{}]", items.join(", "))
}

/// The enabled headers.
pub(super) fn headers(request: &Request) -> String {
    pairs(
        request
            .headers
            .iter()
            .filter(|header| header.enabled && !header.name.trim().is_empty())
            .map(|header| (header.name.as_str(), header.value.as_str())),
    )
}

/// The values of the path variables.
pub(super) fn path_params(request: &Request) -> String {
    pairs(
        request
            .path_params
            .iter()
            .map(|param| (param.name.as_str(), param.value.as_str())),
    )
}

/// The body as a `Body` literal.
pub(super) fn body(body: &Body) -> String {
    let text = |text: &str, content_type: &str| {
        format!(
            "{{ kind: 'text', text: {}, contentType: {} }}",
            literal(text),
            literal(content_type)
        )
    };
    match body {
        Body::None => String::from("{ kind: 'none' }"),
        Body::Json(json) => text(json, media_type::JSON),
        Body::Text(plain) => text(plain, media_type::TEXT),
        Body::Form(fields) => format!(
            "{{ kind: 'form', fields: {} }}",
            pairs(
                fields
                    .iter()
                    .filter(|field| field.enabled)
                    .map(|field| (field.name.as_str(), field.value.as_str()))
            )
        ),
        Body::Multipart(fields) => {
            let items: Vec<String> = fields
                .iter()
                .filter(|field| field.enabled)
                .map(|field| {
                    format!(
                        "[{}, {}, {}]",
                        literal(&field.name),
                        literal(&field.value),
                        field.file
                    )
                })
                .collect();
            format!("{{ kind: 'multipart', fields: [{}] }}", items.join(", "))
        }
        Body::GraphQl(graphql) => format!(
            "{{ kind: 'graphql', query: {}, variables: {}, operation: {} }}",
            literal(&graphql.query),
            literal(&graphql.variables),
            literal(&graphql.operation)
        ),
        Body::Binary(path) => format!("{{ kind: 'file', path: {} }}", literal(path)),
    }
}
