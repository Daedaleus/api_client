//! Script adapter: implements the [`ScriptRunner`] port with `QuickJS`
//! (`rquickjs`, quickjs-ng); TypeScript is stripped with oxc first
//! ([ADR S1](../../../docs/adr/s1-script-runtime.md)).
//!
//! - this file: [`QuickJsRunner`] and the API declarations.
//! - `strip`: TypeScript → JavaScript.
//! - `engine`: one run in a fresh, limited runtime.
//! - `flow`, `flow.js`: running flows, which send requests of the collection.
//! - `prelude.js`: the script API, built from the run's input in JavaScript.
//! - `chai.js`, `compat.js`: chai-style assertions and the `pm` / `bru`
//!   objects, so scripts imported from Postman and Bruno run unchanged.
//! - [`assist`]: checking and completing scripts ([`TsAssist`], ADR S2).
//!
//! Scripts reach nothing but the API in [`API_DECLARATIONS`], flows in
//! [`FLOW_DECLARATIONS`]: `QuickJS` has no
//! file, network or timer functions, and the host adds none.

pub mod assist;
mod engine;
mod flow;
mod strip;

use std::time::Duration;

pub use assist::{TsAssist, TypeScriptFiles};
pub use engine::Limits;

use cdog_app::ports::{FlowHost, FlowJob, ScriptError, ScriptJob, ScriptOutcome, ScriptRunner};

/// The script API as TypeScript declarations – for the checker, completion
/// and documentation.
pub const API_DECLARATIONS: &str = concat!(
    include_str!("../api/shared-api.d.ts"),
    "
",
    include_str!("../api/script-api.d.ts"),
    "
",
    include_str!("../api/compat.d.ts"),
);

/// The API of flows, likewise.
pub const FLOW_DECLARATIONS: &str = concat!(
    include_str!("../api/shared-api.d.ts"),
    "
",
    include_str!("../api/flow-api.d.ts"),
);

/// Runs every script and flow in a fresh `QuickJS` runtime on Tokio's blocking pool.
#[derive(Debug, Clone, Copy, Default)]
pub struct QuickJsRunner {
    limits: Limits,
    flow_limits: FlowLimits,
}

/// Flows wait for responses, so they get more time than scripts.
#[derive(Debug, Clone, Copy)]
struct FlowLimits(Limits);

impl Default for FlowLimits {
    fn default() -> Self {
        Self(Limits {
            time: FLOW_TIME,
            ..Limits::default()
        })
    }
}

/// Time a flow file may take, its requests included.
const FLOW_TIME: Duration = Duration::from_mins(5);

impl QuickJsRunner {
    /// A runner with these limits per script.
    #[must_use]
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            ..Self::default()
        }
    }
}

impl ScriptRunner for QuickJsRunner {
    async fn run(&self, job: ScriptJob) -> Result<ScriptOutcome, ScriptError> {
        let limits = self.limits;
        tokio::task::spawn_blocking(move || engine::run(&job, limits))
            .await
            .unwrap_or_else(|error| Err(ScriptError::Failed(error.to_string())))
    }

    async fn run_flow(&self, job: FlowJob, host: impl FlowHost) -> Result<(), ScriptError> {
        let FlowLimits(limits) = self.flow_limits;
        let runtime = tokio::runtime::Handle::current();
        tokio::task::spawn_blocking(move || flow::run_flow(&job, host, limits, &runtime))
            .await
            .unwrap_or_else(|error| Err(ScriptError::Failed(error.to_string())))
    }
}

#[cfg(test)]
#[path = "tests/lib.rs"]
mod tests;
