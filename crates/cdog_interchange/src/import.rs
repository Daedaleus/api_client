//! Importing a collection from another tool's file: the format is detected
//! from the content, so the user picks a file and nothing else.

use cdog_domain::collection::Collection;
use cdog_domain::environment::Environment;
use serde_json::Value;
use url::Url;

use crate::contract::Contract;
use crate::insomnia::v5::Format5;
use crate::{har, insomnia, openapi, postman, wsdl};

/// A converted collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    /// The collection.
    pub collection: Collection,
    /// Environments that came with it (Bruno, Insomnia, `OpenAPI` servers).
    pub environments: Vec<Environment>,
    /// What the description says about responses (`OpenAPI`).
    pub contract: Contract,
    /// What could not be taken over, in the order it was met.
    pub skipped: Vec<Skipped>,
}

/// Something that was not taken over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// Name of the collection, folder or request.
    pub item: String,
    /// What.
    pub what: SkippedKind,
}

/// Kinds of [`Skipped`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkippedKind {
    /// A declarative assertion without counterpart (Bruno `assert`), as
    /// written, e.g. `res.status: between 200 299`.
    Assertion(String),
    /// An auth type without counterpart, e.g. `oauth2`.
    Auth(String),
    /// A body type without counterpart, e.g. a mode of a newer Postman.
    Body(String),
    /// Headers of a folder or the collection (only requests have headers).
    Headers,
    /// Entries of a recording (HAR) that are no API calls, e.g. 12 of kind
    /// `image`: only XHR and fetch requests are taken over.
    Resources {
        /// The recorded kind, e.g. `script`.
        kind: String,
        /// How many.
        count: usize,
    },
    /// A request kind without counterpart, e.g. `gRPC`.
    RequestKind(String),
    /// A template tag without counterpart (Insomnia), e.g. `response`; it
    /// stays in the text as written.
    TemplateTag(String),
    /// An `OpenAPI` server given relative to where the description is
    /// served, e.g. `/api/v3`: the host is unknown, so `baseUrl` got
    /// `http://localhost` in front.
    RelativeServer(String),
    /// Parts of an `OpenAPI` description in another file that could not be
    /// read or is somewhere else, e.g. `./models.yaml`.
    OtherFile(String),
    /// Webhooks and callbacks of an `OpenAPI` description, and how many:
    /// calls the server makes, so there is nothing to send.
    ServerCalls(usize),
    /// A second login an `OpenAPI` operation needs at the same time: its
    /// security scheme, e.g. `client-certificate`. A request has one auth.
    FurtherLogin(String),
    /// OAuth 2 of an `OpenAPI` description without the token URL the app
    /// needs (the outdated implicit flow has none): what was filled in, a
    /// guess from the sign-in URL; empty if there is none.
    TokenUrl(String),
    /// `OpenID` Connect: the sign-in and token URLs are not in the description
    /// but at this address.
    OpenIdConnect(String),
    /// Export: a secret variable written without its value, e.g. `token`.
    SecretValue(String),
    /// Export: a flow with a syntax error or an `await` outside its tests.
    Flow,
    /// Export: a setting the other tool has no place for.
    Setting(ItemSetting),
    /// Export: a secret variable read from an environment variable of the
    /// process instead, e.g. `apiToken` from `API_TOKEN`.
    SecretFromEnvironment {
        /// The variable.
        name: String,
        /// The environment variable.
        variable: String,
    },
    /// Export: a script written for another tool's script API (`pm`,
    /// `bru`, `insomnia`), kept only as a comment.
    ForeignScript,
}

/// Settings of a request, folder or collection, as reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemSetting {
    /// The time limit.
    Timeout,
    /// Following redirects.
    Redirects,
    /// The certificate check.
    CertificateCheck,
    /// Using the cookie jar.
    Cookies,
}

/// Why a file cannot be imported.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImportError {
    /// Neither JSON, YAML nor XML.
    #[error("neither JSON, YAML nor XML: {0}")]
    Parse(String),
    /// A format this program does not read.
    #[error("not a Postman, Insomnia, HAR, OpenAPI or WSDL file")]
    Unknown,
    /// A folder without `bruno.json`: no Bruno collection.
    #[error("no Bruno collection here (bruno.json is missing)")]
    NotBruno,
    /// Swagger before 2.0, e.g. `1.2`.
    #[error("Swagger {0} is not supported, only Swagger 2.0 and OpenAPI 3")]
    OldSwagger(String),
    /// WSDL 2.0, which hardly any service uses.
    #[error("WSDL 2.0 is not supported, only WSDL 1.1")]
    NewWsdl,
    /// A WSDL description without operations to call over SOAP and HTTP.
    #[error("this WSDL file describes no SOAP service over HTTP")]
    NoSoap,
    /// An Insomnia file (format 5) without requests, e.g. `environment`.
    #[error("this Insomnia file holds no requests ({0}); export a collection instead")]
    InsomniaKind(String),
}

/// Converts a Postman collection, an Insomnia export, a HAR file or an
/// `OpenAPI` 3 or Swagger 2.0 description (JSON or YAML) or a WSDL 1.1
/// description, whichever `text` is.
///
/// # Errors
/// [`ImportError`] if the text is none of them.
pub fn import_collection(text: &str) -> Result<Imported, ImportError> {
    import_collection_from(text, None)
}

/// Like [`import_collection`] for a description downloaded from `origin`:
/// relative `OpenAPI` servers (`/api/v3`) are resolved against it, as a
/// browser would.
///
/// # Errors
/// [`ImportError`] if the text is none of the formats.
pub fn import_collection_from(text: &str, origin: Option<&Url>) -> Result<Imported, ImportError> {
    if wsdl::is_xml(text) {
        return wsdl::import(&[wsdl::Source::alone(text, origin)]);
    }
    from_document(parse(text)?, origin)
}

/// Converts a parsed file; see [`import_collection_from`].
pub(crate) fn from_document(
    document: Value,
    origin: Option<&Url>,
) -> Result<Imported, ImportError> {
    let document = match openapi::swagger2::version(&document) {
        // Without quotes YAML reads `2.0` as the number 2.
        Some(version) if version.starts_with('2') => {
            openapi::swagger2::to_openapi3(&document, origin)
        }
        Some(version) => return Err(ImportError::OldSwagger(version)),
        None => document,
    };
    let document = match insomnia::v5::read(&document) {
        Some(Format5::Requests(export)) => export,
        Some(Format5::Other(kind)) => return Err(ImportError::InsomniaKind(kind)),
        None => document,
    };
    openapi::from_value(&document, origin)
        .or_else(|| insomnia::from_value(&document))
        .or_else(|| har::from_value(&document))
        .or_else(|| postman::from_value(&document))
        .ok_or(ImportError::Unknown)
}

/// Text of a string value; numbers and booleans as written.
pub(crate) fn text_of(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

/// An imported OAuth 2 redirect URL if the app can receive it; empty (any
/// free port) otherwise, e.g. for the web callbacks of other tools.
pub(crate) fn loopback_redirect(url: &str) -> String {
    match url::Url::parse(url.trim()) {
        Ok(parsed) if cdog_domain::auth::is_loopback_redirect(&parsed) => url.trim().to_owned(),
        _ => String::new(),
    }
}

/// The document in `text`: JSON, else YAML (which also covers most JSON).
pub(crate) fn parse(text: &str) -> Result<Value, ImportError> {
    if let Ok(value) = serde_json::from_str(text) {
        return Ok(value);
    }
    let documents = yaml_rust2::YamlLoader::load_from_str(text)
        .map_err(|error| ImportError::Parse(error.to_string()))?;
    documents
        .into_iter()
        .next()
        .map(yaml_to_json)
        .ok_or_else(|| ImportError::Parse("empty document".into()))
}

fn yaml_to_json(yaml: yaml_rust2::Yaml) -> Value {
    use yaml_rust2::Yaml;
    match yaml {
        Yaml::Real(text) => text
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map_or(Value::String(text), Value::Number),
        Yaml::Integer(number) => Value::Number(number.into()),
        Yaml::String(text) => Value::String(text),
        Yaml::Boolean(flag) => Value::Bool(flag),
        Yaml::Array(items) => Value::Array(items.into_iter().map(yaml_to_json).collect()),
        Yaml::Hash(entries) => Value::Object(
            entries
                .into_iter()
                .map(|(key, value)| (yaml_key(key), yaml_to_json(value)))
                .collect(),
        ),
        Yaml::Alias(_) | Yaml::Null | Yaml::BadValue => Value::Null,
    }
}

/// Map keys as text (`200:` in YAML is a number, but a status in `OpenAPI`).
fn yaml_key(key: yaml_rust2::Yaml) -> String {
    match yaml_to_json(key) {
        Value::String(text) => text,
        other => other.to_string(),
    }
}

#[cfg(test)]
#[path = "tests/import.rs"]
mod tests;
