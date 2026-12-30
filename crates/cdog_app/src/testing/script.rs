//! Test double for running scripts.

use std::collections::VecDeque;
use std::sync::Mutex;

use super::lock;
use crate::ports::{
    FlowHost, FlowJob, FlowReply, FlowRow, FlowSend, FlowTest, ScriptError, ScriptJob,
    ScriptOutcome, ScriptRunner,
};

/// A [`ScriptRunner`] that answers with queued results and records the jobs.
/// Without a queued result a script changes nothing and logs nothing.
#[derive(Debug, Default)]
pub struct FakeScriptRunner {
    results: Mutex<VecDeque<Result<ScriptOutcome, ScriptError>>>,
    jobs: Mutex<Vec<ScriptJob>>,
    flows: Mutex<VecDeque<FakeFlow>>,
    flow_jobs: Mutex<Vec<FlowJob>>,
    replies: Mutex<Vec<Result<FlowReply, String>>>,
    data: Mutex<Vec<Result<Vec<FlowRow>, String>>>,
}

/// What a flow does when the fake runs it.
#[derive(Debug)]
pub struct FakeFlow {
    /// Its steps, in order.
    pub steps: Vec<FakeFlowStep>,
    /// How it ends.
    pub result: Result<(), ScriptError>,
}

/// One step of a [`FakeFlow`].
#[derive(Debug)]
pub enum FakeFlowStep {
    /// Sends a request.
    Send(FlowSend),
    /// Reads a data file.
    DataFile(String),
    /// Finishes a test.
    Finish(FlowTest),
}

impl FakeScriptRunner {
    /// A runner without queued results.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues the result of the next script.
    #[must_use]
    pub fn result(self, result: Result<ScriptOutcome, ScriptError>) -> Self {
        lock(&self.results).push_back(result);
        self
    }

    /// Queues what the next flow does. Without one a flow does nothing.
    #[must_use]
    pub fn flow(self, steps: Vec<FakeFlowStep>, result: Result<(), ScriptError>) -> Self {
        lock(&self.flows).push_back(FakeFlow { steps, result });
        self
    }

    /// All flows run so far.
    #[must_use]
    pub fn flow_jobs(&self) -> Vec<FlowJob> {
        lock(&self.flow_jobs).clone()
    }

    /// What the flows read from data files, in order.
    #[must_use]
    pub fn data(&self) -> Vec<Result<Vec<FlowRow>, String>> {
        lock(&self.data).clone()
    }

    /// What the flows got back for their requests, in order.
    #[must_use]
    pub fn replies(&self) -> Vec<Result<FlowReply, String>> {
        lock(&self.replies).clone()
    }

    /// All jobs run so far.
    #[must_use]
    pub fn jobs(&self) -> Vec<ScriptJob> {
        lock(&self.jobs).clone()
    }
}

impl ScriptRunner for FakeScriptRunner {
    fn run(
        &self,
        job: ScriptJob,
    ) -> impl Future<Output = Result<ScriptOutcome, ScriptError>> + Send {
        let result = lock(&self.results).pop_front().unwrap_or_else(|| {
            Ok(ScriptOutcome {
                request: job.request.clone(),
                ..ScriptOutcome::default()
            })
        });
        lock(&self.jobs).push(job);
        std::future::ready(result)
    }

    async fn run_flow(&self, job: FlowJob, host: impl FlowHost) -> Result<(), ScriptError> {
        lock(&self.flow_jobs).push(job);
        let Some(flow) = lock(&self.flows).pop_front() else {
            return Ok(());
        };
        for step in flow.steps {
            match step {
                FakeFlowStep::Send(send) => {
                    let reply = host.send(send).await;
                    lock(&self.replies).push(reply);
                }
                FakeFlowStep::DataFile(name) => {
                    let rows = host.data_file(&name);
                    lock(&self.data).push(rows);
                }
                FakeFlowStep::Finish(test) => host.test_finished(test),
            }
        }
        flow.result
    }
}
