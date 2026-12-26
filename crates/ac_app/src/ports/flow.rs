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

/// A finished `test(…)` of a flow.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FlowTest {
    /// The test's name.
    pub name: String,
    /// Why it failed; `None` if it passed.
    pub failure: Option<String>,
    /// Why the attempts before the last one failed, if it was retried.
    pub retried: Vec<String>,
    /// Lines logged since the last test.
    pub logs: Vec<String>,
    /// Variables set with `env.set` since the last call, in order.
    pub set: Vec<(String, String)>,
    /// How long it took.
    pub elapsed_ms: u64,
}
