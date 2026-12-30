//! Running flows: test files that send several requests of a collection.
//! The script engine runs the file; everything it needs from outside goes
//! through [`FlowHost`], so a flow can send nothing but saved requests.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use super::script::ScriptResponse;

/// One flow file to run.
#[derive(Debug, Clone, Default)]
pub struct FlowJob {
    /// TypeScript or JavaScript.
    pub source: String,
    /// What `env.get` returns at the start.
    pub variables: Vec<(String, String)>,
    /// How often a failing test runs again, unless it says so itself.
    pub retries: u32,
    /// Set to stop the flow.
    pub cancel: Arc<AtomicBool>,
}

/// What a flow may do: send requests of its collection, report its tests.
pub trait FlowHost: Send + Sync + 'static {
    /// Sends a request of the collection with its scripts. The error is the
    /// message the flow sees.
    fn send(&self, send: FlowSend) -> impl Future<Output = Result<FlowReply, String>> + Send;

    /// The rows of the data file `name` next to the flow.
    ///
    /// # Errors
    /// If it cannot be read: the message the flow sees.
    fn data_file(&self, name: &str) -> Result<Vec<FlowRow>, String>;

    /// A test of the flow is done.
    fn test_finished(&self, test: FlowTest);
}

/// A row of a data file: names and values.
pub type FlowRow = Vec<(String, String)>;

/// A `send(…)` of a flow.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FlowSend {
    /// Folder names and request name, e.g. `Auth/Login`.
    pub path: String,
    /// What differs from the saved request, for this sending only.
    pub overrides: FlowOverrides,
    /// Variables set with `env.set` since the last call, in order.
    pub set: Vec<(String, String)>,
}

/// What a flow changes about a request it sends.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FlowOverrides {
    /// Variables, stronger than all others.
    pub variables: Vec<(String, String)>,
    /// Headers, replacing those of the same name.
    pub headers: Vec<(String, String)>,
    /// The body text.
    pub body: Option<String>,
}

/// The answer to a [`FlowSend`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FlowReply {
    /// The response.
    pub response: ScriptResponse,
    /// What `env.get` returns from now on (scripts may have set some).
    pub variables: Vec<(String, String)>,
}

/// Something that happened in a test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowEntry {
    /// How many steps are around it.
    pub depth: u32,
    /// When it began, counted from the start of the test.
    pub start_ms: u64,
    /// How long it took.
    pub elapsed_ms: u64,
    /// What it was.
    pub event: FlowEvent,
}

/// See [`FlowEntry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlowEvent {
    /// A `step(…)`; what happened in it follows with a greater depth.
    Step {
        /// The step's name.
        name: String,
        /// Why it failed; `None` if it passed.
        failure: Option<String>,
    },
    /// The next of the test's calls of [`FlowHost::send`].
    Request,
    /// An `expect(…)`.
    Check {
        /// What was expected.
        text: String,
        /// Whether it was so.
        passed: bool,
    },
    /// A logged line.
    Log {
        /// The line.
        text: String,
    },
    /// The test failed and runs again.
    Retry {
        /// Number of the attempt that begins, from 2.
        attempt: u32,
    },
}

/// A finished `test(…)` of a flow.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FlowTest {
    /// The test's name.
    pub name: String,
    /// Why it failed; `None` if it passed.
    pub failure: Option<String>,
    /// Why the attempts before the last one failed, if it was retried.
    pub retried: Vec<String>,
    /// What happened since the last test, in order.
    pub timeline: Vec<FlowEntry>,
    /// Variables set with `env.set` since the last call, in order.
    pub set: Vec<(String, String)>,
    /// How long it took.
    pub elapsed_ms: u64,
}
