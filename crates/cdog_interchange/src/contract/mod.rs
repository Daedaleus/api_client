//! What an imported description promises about responses: per request the
//! documented statuses and the JSON schema of their bodies. Every response
//! can be checked against it without a script.
//!
//! - this file: the promise, and how it is kept as JSON.
//! - `check`: a response compared with it.
//!
//! Only the parts of a schema that are checked are kept (see
//! `openapi::contract`), so the file stays small.

mod check;

use std::collections::{BTreeMap, HashMap};

use cdog_domain::collection::ItemId;
use cdog_domain::source::SourceRequest;
use serde_json::{Map, Value, json};

pub use check::{Finding, FindingKind};

const DEFINITIONS: &str = "definitions";
const REQUESTS: &str = "requests";
const NAME: &str = "name";
const RESPONSES: &str = "responses";
const SCHEMA: &str = "schema";
const OTHER_FORMATS: &str = "otherFormats";

/// The documented responses of a collection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Contract {
    /// Per request.
    pub requests: BTreeMap<ItemId, RequestContract>,
    /// Shared schemas by the `$ref` that points to them.
    pub definitions: Map<String, Value>,
}

/// The documented responses of one request.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RequestContract {
    /// The request's name when imported, for people reading the file.
    pub name: String,
    /// By status as documented: `200`, `4XX` or `default`.
    pub responses: BTreeMap<String, ResponseContract>,
}

/// One documented response.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResponseContract {
    /// What its JSON looks like; `None` if that is not documented.
    pub schema: Option<Value>,
    /// It may also come in a format that is not JSON.
    pub other_formats: bool,
}

/// Why JSON is no [`Contract`]: the part that is missing or wrong.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}: missing or invalid")]
pub struct InvalidContract(String);

impl Contract {
    /// Whether nothing is documented.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.requests.is_empty()
    }

    /// The same for a collection in which the requests of the import
    /// (`imported`) have other ids (`current`); both name them by their key.
    #[must_use]
    pub fn moved(&self, imported: &[SourceRequest], current: &[SourceRequest]) -> Self {
        let current: HashMap<&str, ItemId> = current
            .iter()
            .map(|request| (request.key.as_str(), request.id))
            .collect();
        let requests = imported
            .iter()
            .filter_map(|request| {
                let id = current.get(request.key.as_str())?;
                Some((*id, self.requests.get(&request.id)?.clone()))
            })
            .collect();
        Self {
            requests,
            definitions: self.definitions.clone(),
        }
    }

    /// As JSON, e.g. for a file.
    #[must_use]
    pub fn to_json(&self) -> Map<String, Value> {
        let requests: Map<String, Value> = self
            .requests
            .iter()
            .map(|(id, request)| (id.to_string(), request.to_json()))
            .collect();
        let mut json = Map::new();
        json.insert(REQUESTS.into(), requests.into());
        json.insert(DEFINITIONS.into(), self.definitions.clone().into());
        json
    }

    /// Reads what [`Self::to_json`] wrote; unknown parts are ignored.
    ///
    /// # Errors
    /// [`InvalidContract`] if a part is missing or something else.
    pub fn from_json(json: &Map<String, Value>) -> Result<Self, InvalidContract> {
        let requests = object(json, REQUESTS)?
            .iter()
            .map(|(id, request)| {
                let invalid = || InvalidContract(format!("{REQUESTS}.{id}"));
                let request = request.as_object().ok_or_else(invalid)?;
                Ok((
                    id.parse().map_err(|_| invalid())?,
                    RequestContract::from_json(request)?,
                ))
            })
            .collect::<Result<_, InvalidContract>>()?;
        Ok(Self {
            requests,
            definitions: object(json, DEFINITIONS)?.clone(),
        })
    }
}

impl RequestContract {
    fn to_json(&self) -> Value {
        let responses: Map<String, Value> = self
            .responses
            .iter()
            .map(|(status, response)| {
                let mut json = Map::new();
                if let Some(schema) = &response.schema {
                    json.insert(SCHEMA.into(), schema.clone());
                }
                if response.other_formats {
                    json.insert(OTHER_FORMATS.into(), true.into());
                }
                (status.clone(), json.into())
            })
            .collect();
        json!({ NAME: self.name, RESPONSES: responses })
    }

    fn from_json(json: &Map<String, Value>) -> Result<Self, InvalidContract> {
        let responses = object(json, RESPONSES)?.iter().map(|(status, response)| {
            let response = ResponseContract {
                schema: response.get(SCHEMA).cloned(),
                other_formats: response.get(OTHER_FORMATS) == Some(&Value::Bool(true)),
            };
            (status.clone(), response)
        });
        Ok(Self {
            name: json
                .get(NAME)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            responses: responses.collect(),
        })
    }
}

fn object<'v>(
    json: &'v Map<String, Value>,
    key: &str,
) -> Result<&'v Map<String, Value>, InvalidContract> {
    json.get(key)
        .and_then(Value::as_object)
        .ok_or_else(|| InvalidContract(key.to_owned()))
}

#[cfg(test)]
#[path = "../tests/contract.rs"]
mod tests;
