//! The result of running flows (see `App::run_flows`).

use serde::Serialize;

use crate::command::RunId;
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
    /// What happened, in order.
    pub timeline: Vec<FlowTimelineEntry>,
}

/// Something that happened in a test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FlowTimelineEntry {
    /// How many steps (or, for a line a script logged, requests) are around
    /// it.
    pub depth: u32,
    /// When it began, counted from the start of the test.
    pub start_ms: u64,
    /// How long it took.
    pub elapsed_ms: u64,
    /// What it was.
    pub event: FlowTimelineEvent,
}

/// See [`FlowTimelineEntry`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FlowTimelineEvent {
    /// A named part of the test.
    Step {
        /// Its name.
        name: String,
        /// Why it failed; `None` if it passed.
        failure: Option<String>,
    },
    /// A request was sent.
    Request {
        /// Which, and what came back.
        request: FlowRequestResult,
    },
    /// Something was checked.
    Check {
        /// What was expected.
        text: String,
        /// Whether it was so.
        passed: bool,
    },
    /// The flow or a script of its requests logged a line.
    Log {
        /// The line.
        text: String,
    },
    /// The test failed and ran again.
    Retry {
        /// Number of the attempt that began, from 2.
        attempt: u32,
    },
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
    /// This sending in [`crate::AppEvent::FlowRequestSent`]; only in the
    /// app, not on the command line.
    pub run_id: Option<RunId>,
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
