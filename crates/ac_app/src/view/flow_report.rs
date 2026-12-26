//! The result of running flows (see `App::run_flows`).

use serde::Serialize;

use crate::text::UserText;
use crate::view::RunResultOutcome;

/// What the flows did, in the order they ran.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FlowReport {
    /// One entry per flow.
    pub flows: Vec<FlowResult>,
}

/// The result of one flow file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FlowResult {
    /// The flow's name.
    pub name: String,
    /// Its finished tests, in order.
    pub tests: Vec<FlowTestResult>,
    /// Why the flow broke off, if it did (a syntax error, the time limit).
    pub error: Option<UserText>,
}

/// The result of one test of a flow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FlowTestResult {
    /// The test's name.
    pub name: String,
    /// Why it failed; `None` if it passed.
    pub failure: Option<String>,
    /// Why the attempts before the last one failed, if it was retried.
    pub retried: Vec<String>,
    /// How long it took.
    pub elapsed_ms: u64,
    /// The requests it sent, in order.
    pub requests: Vec<FlowRequestResult>,
    /// Lines the flow and the scripts of its requests logged.
    pub logs: Vec<String>,
}

/// A request a flow sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FlowRequestResult {
    /// Folder names and request name, e.g. `Auth/Login`.
    pub path: String,
    /// Method.
    pub method: String,
    /// What happened.
    pub outcome: RunResultOutcome,
}

impl FlowTestResult {
    /// Whether the test passed.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.failure.is_none()
    }
}

impl FlowResult {
    /// Whether the flow ran to its end and all its tests passed.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.error.is_none() && self.tests.iter().all(FlowTestResult::passed)
    }
}

impl FlowReport {
    /// Whether every flow passed.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.flows.iter().all(FlowResult::passed)
    }
}
