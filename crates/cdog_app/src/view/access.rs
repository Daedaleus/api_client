//! Comparing roles: the same requests sent with several environments, and
//! the status expected of each.

use serde::{Deserialize, Serialize};

use crate::view::{RunResult, RunResultOutcome, RunStop};

/// The settings of a comparison from the runs area.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComparisonSettings {
    /// The folder or request to send; the whole collection if `None`.
    #[serde(default)]
    pub item_id: Option<String>,
    /// The environments, one per role.
    pub environment_ids: Vec<String>,
    /// The request or folder to send first with every role, e.g. a login.
    #[serde(default)]
    pub before_id: Option<String>,
    /// Only requests that read (`GET`, `HEAD`, `OPTIONS` without a body).
    #[serde(default)]
    pub read_only: bool,
    /// Pause between two requests, in milliseconds.
    #[serde(default)]
    pub delay_ms: u32,
}

/// The status expected of a request with an environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ExpectedStatusView {
    /// The request.
    pub request_id: String,
    /// The environment.
    pub environment_id: String,
    /// The status code; `None` when saving: expect nothing any more.
    pub status: Option<u16>,
}

/// What is expected of the roles of a collection.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ExpectedAccessView {
    /// The request or folder sent first with every role.
    pub before_id: Option<String>,
    /// Per request and environment.
    pub statuses: Vec<ExpectedStatusView>,
}

/// The result of one request with one role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessResult {
    /// The environment by its path of names (`DEV/Customer`).
    pub environment: String,
    /// The status it should have; `None` for a request sent first.
    pub expected: Option<u16>,
    /// What happened.
    #[serde(flatten)]
    pub result: RunResult,
}

impl AccessResult {
    /// Whether the role got what it should. A request sent first only has
    /// to work: without the login the rest says nothing.
    #[must_use]
    pub fn passed(&self) -> bool {
        match (&self.result.outcome, self.expected) {
            (RunResultOutcome::Response { status, .. }, Some(expected)) => *status == expected,
            _ => self.result.responded(true),
        }
    }
}

/// What a check of the expectations found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessReport {
    /// One entry per role and request, in the order they were sent.
    pub results: Vec<AccessResult>,
    /// Why it ended early, if it did.
    pub stopped: Option<RunStop>,
}

impl AccessReport {
    /// How many results are not as expected.
    #[must_use]
    pub fn failed(&self) -> usize {
        self.results
            .iter()
            .filter(|result| !result.passed())
            .count()
    }
}
