//! Running request scripts (ADR S1: `QuickJS` with TypeScript stripped by
//! oxc, in `cdog_scripting`).

use std::future::Future;
use std::sync::Arc;

use cdog_domain::script::ScriptPhase;

use super::flow::{FlowHost, FlowJob};
use crate::text::{UserText, keys};

/// Runs the scripts of requests.
pub trait ScriptRunner: Send + Sync + 'static {
    /// Runs one script with a fresh, limited engine.
    fn run(
        &self,
        job: ScriptJob,
    ) -> impl Future<Output = Result<ScriptOutcome, ScriptError>> + Send;

    /// Runs a flow to its end; what it does goes through `host`. The error
    /// is why the flow itself broke off – failed tests are no error.
    fn run_flow(
        &self,
        job: FlowJob,
        host: impl FlowHost,
    ) -> impl Future<Output = Result<(), ScriptError>> + Send;
}

impl<T: ScriptRunner> ScriptRunner for Arc<T> {
    fn run(
        &self,
        job: ScriptJob,
    ) -> impl Future<Output = Result<ScriptOutcome, ScriptError>> + Send {
        T::run(self, job)
    }

    fn run_flow(
        &self,
        job: FlowJob,
        host: impl FlowHost,
    ) -> impl Future<Output = Result<(), ScriptError>> + Send {
        T::run_flow(self, job, host)
    }
}

/// One script run: the script and what it sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptJob {
    /// Before sending or after the response.
    pub phase: ScriptPhase,
    /// TypeScript or JavaScript.
    pub source: String,
    /// Before sending: the request as entered (with `{{variables}}`), which
    /// the script may change. After the response: the request as sent.
    pub request: ScriptRequest,
    /// After the response only.
    pub response: Option<ScriptResponse>,
    /// What `env.get` returns: every variable that applies, by name.
    pub variables: Vec<(String, String)>,
}

/// The request as a script sees it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScriptRequest {
    /// Method, e.g. `POST`.
    pub method: String,
    /// URL.
    pub url: String,
    /// Headers that are sent, in order.
    pub headers: Vec<(String, String)>,
    /// The body if it is text (JSON or plain text); `None` for other bodies,
    /// which scripts can neither read nor replace.
    pub body: Option<String>,
}

/// The response as a script sees it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScriptResponse {
    /// Status code.
    pub status: u16,
    /// Headers as received.
    pub headers: Vec<(String, String)>,
    /// Body as text (invalid UTF-8 replaced).
    pub body: String,
    /// Time until the whole response was read.
    pub time_ms: u64,
}

/// What a script did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScriptOutcome {
    /// The request after the script (only used before sending).
    pub request: ScriptRequest,
    /// Variables the script set with `env.set`, in order.
    pub variables: Vec<(String, String)>,
    /// Lines the script logged.
    pub logs: Vec<String>,
    /// Tests the script ran with `test(…)`, in order.
    pub tests: Vec<TestResult>,
}

/// The result of one `test(…)` in a script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestResult {
    /// The test's name.
    pub name: String,
    /// Whether every check in it held.
    pub passed: bool,
    /// Why it failed, e.g. `expected 404 to be 200`.
    pub message: Option<String>,
}

/// Why a script did not finish.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ScriptError {
    /// The script is not valid TypeScript.
    #[error("syntax error in line {line}: {message}")]
    Syntax {
        /// 1-based line in the script.
        line: usize,
        /// What is wrong.
        message: String,
    },
    /// The script threw an error; its line is unknown.
    #[error("{0}")]
    Failed(String),
    /// The script threw an error in a line of the script.
    #[error("{message} (line {line})")]
    Thrown {
        /// 1-based line in the script as written.
        line: usize,
        /// The error, e.g. `TypeError: cannot read property 'x' of undefined`.
        message: String,
    },
    /// The script ran longer than allowed.
    #[error("stopped after {seconds} s")]
    TimedOut {
        /// The time limit.
        seconds: u64,
    },
    /// The script used more memory than allowed.
    #[error("used more than {megabytes} MB of memory")]
    OutOfMemory {
        /// The memory limit.
        megabytes: usize,
    },
    /// The user stopped it (flows).
    #[error("cancelled")]
    Cancelled,
}

impl ScriptError {
    /// The text to show the user, naming the phase.
    #[must_use]
    pub fn user_text(&self, phase: ScriptPhase) -> UserText {
        let key = match phase {
            ScriptPhase::PreRequest => keys::SCRIPT_PRE_REQUEST,
            ScriptPhase::PostResponse => keys::SCRIPT_POST_RESPONSE,
        };
        UserText::new(key).with("detail", self.to_string())
    }

    /// The text to show the user if a flow broke off.
    #[must_use]
    pub fn flow_text(&self) -> UserText {
        UserText::new(keys::FLOW).with("detail", self.to_string())
    }

    /// The text to show the user for a script of the folder or collection
    /// `owner` (its name); `None` is the request's own script.
    #[must_use]
    pub fn user_text_of(&self, phase: ScriptPhase, owner: Option<&str>) -> UserText {
        let Some(owner) = owner else {
            return self.user_text(phase);
        };
        let key = match phase {
            ScriptPhase::PreRequest => keys::SCRIPT_PRE_REQUEST_OF,
            ScriptPhase::PostResponse => keys::SCRIPT_POST_RESPONSE_OF,
        };
        UserText::new(key)
            .with("owner", owner)
            .with("detail", self.to_string())
    }
}
