//! A response compared with the description its request was imported from.

use cdog_interchange::contract::{Finding, FindingKind};
use serde::Serialize;

use super::TestResultView;
use crate::text::{UserText, keys};

/// More findings than anybody reads are only counted.
const MAX_FINDINGS: usize = 200;
/// The test a run gets for the comparison; the same in every language, like
/// the names of other tests.
const TEST_NAME: &str = "OpenAPI schema";

/// The result of the comparison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SchemaCheckView {
    /// What differs, the first ones.
    pub findings: Vec<SchemaFindingView>,
    /// How many more there are.
    pub more: u32,
    /// Why nothing could be compared.
    pub error: Option<UserText>,
}

/// One difference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SchemaFindingView {
    /// Where, e.g. `$.items[0].price`.
    pub place: String,
    /// What.
    pub text: UserText,
    /// In how many entries of lists.
    pub count: u32,
    /// Only worth a look: the response is still valid.
    pub hint: bool,
}

/// What the comparison found, or why there was none.
pub(crate) type SchemaCheck = Result<Vec<Finding>, UserText>;

impl SchemaCheckView {
    /// The view of a comparison.
    pub(crate) fn new(check: &SchemaCheck) -> Self {
        let (findings, error) = match check {
            Ok(findings) => (findings.as_slice(), None),
            Err(error) => (&[][..], Some(error.clone())),
        };
        let more = findings.len().saturating_sub(MAX_FINDINGS);
        Self {
            findings: findings
                .iter()
                .take(MAX_FINDINGS)
                .map(|finding| SchemaFindingView {
                    place: finding.place.clone(),
                    text: text_of(&finding.kind),
                    count: u32::try_from(finding.count).unwrap_or(u32::MAX),
                    hint: finding.kind.is_hint(),
                })
                .collect(),
            more: u32::try_from(more).unwrap_or(u32::MAX),
            error,
        }
    }
}

/// The comparison as a test of a run. Hints do not fail it.
pub(crate) fn as_test(check: &SchemaCheck) -> TestResultView {
    let message = match check {
        Ok(findings) => {
            let problems: Vec<String> = findings
                .iter()
                .filter(|finding| !finding.kind.is_hint())
                .take(MAX_FINDINGS)
                .map(ToString::to_string)
                .collect();
            (!problems.is_empty()).then(|| problems.join("; "))
        }
        Err(error) => Some(error.args.values().cloned().collect::<Vec<_>>().join(": ")),
    };
    TestResultView {
        name: TEST_NAME.to_owned(),
        passed: message.is_none(),
        message,
    }
}

fn text_of(kind: &FindingKind) -> UserText {
    match kind {
        FindingKind::UndocumentedStatus(status) => {
            UserText::new(keys::SCHEMA_STATUS).with("status", status.to_string())
        }
        FindingKind::NoBody => UserText::new(keys::SCHEMA_NO_BODY),
        FindingKind::NotJson => UserText::new(keys::SCHEMA_NOT_JSON),
        FindingKind::Missing => UserText::new(keys::SCHEMA_MISSING),
        FindingKind::WrongType { expected, found } => UserText::new(keys::SCHEMA_TYPE)
            .with("expected", expected)
            .with("found", *found),
        FindingKind::NotAllowed(value) => {
            UserText::new(keys::SCHEMA_NOT_ALLOWED).with("value", value)
        }
        FindingKind::Forbidden => UserText::new(keys::SCHEMA_FORBIDDEN),
        FindingKind::Null => UserText::new(keys::SCHEMA_NULL),
        FindingKind::Undocumented => UserText::new(keys::SCHEMA_UNDOCUMENTED),
    }
}

#[cfg(test)]
#[path = "../tests/view_schema_check.rs"]
mod tests;
