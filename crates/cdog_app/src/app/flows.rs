//! Running flows: TypeScript files of a collection whose tests send several
//! of its requests (see [`crate::ports::flow`]). Each request is sent as the
//! editor would send it, with its scripts; what those set with `env.set`
//! the flow sees, and the other way round.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::App;
use super::flow_host::{Done, Host, lock, without_request};
use crate::command::{CollectionRunId, CommandAck};
use crate::error::AppError;
use crate::event::AppEvent;
use crate::ports::{
    BrowserLogin, CollectionStore, FlowFile, FlowJob, HistoryStore, HttpSender, ScriptAssist,
    ScriptRunner, SecretVault, SettingsStore,
};
use crate::view::{FlowReport, FlowResult, RunStop, SendContext};

/// Which flows to run, and with what.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlowPlan {
    /// Name of the environment to use, if any.
    pub environment: Option<String>,
    /// Only the flow of this name; all if `None`.
    pub only: Option<String>,
    /// How often a failing test runs again, unless it says so itself.
    pub retries: u32,
}

impl<H, S, V, B, R, A, Y, Z> App<H, S, V, B, R, A, Y, Z>
where
    H: HttpSender,
    S: CollectionStore,
    V: SecretVault,
    B: BrowserLogin,
    R: ScriptRunner,
    A: ScriptAssist,
    Y: HistoryStore,
    Z: SettingsStore,
{
    /// Runs the flows of an open collection one after another and reports
    /// what happened. A flow that breaks off does not stop the next.
    ///
    /// # Errors
    /// If the collection is not open, the environment does not exist or
    /// there is no flow to run.
    pub async fn run_flows(
        &self,
        collection_id: &str,
        plan: &FlowPlan,
    ) -> Result<FlowReport, AppError> {
        let opened = self.current(collection_id)?;
        let context = SendContext {
            session: None,
            collection_id: collection_id.to_owned(),
            request_id: None,
            environment_id: super::runner::environment_id(&opened, plan.environment.as_deref())?,
        };
        let mut report = FlowReport::default();
        for flow in chosen(opened.flows, plan.only.as_deref())? {
            let result = self
                .run_flow(&flow, &context, plan.retries, None, &Arc::default())
                .await;
            report.flows.push(result);
        }
        Ok(report)
    }

    /// Starts flows in the background; it can be cancelled like the run of a
    /// collection (see `collection_runs`).
    pub(super) fn start_flow_run(
        &self,
        collection_id: &str,
        environment_id: Option<String>,
        only: Option<&str>,
    ) -> Result<CommandAck, AppError> {
        let flows = chosen(self.current(collection_id)?.flows, only)?;
        let context = SendContext {
            session: None,
            collection_id: collection_id.to_owned(),
            request_id: None,
            environment_id,
        };
        let total = u32::try_from(flows.len()).unwrap_or(u32::MAX);
        let id = CollectionRunId(self.inner.next_run.fetch_add(1, Ordering::Relaxed));
        let cancel = Arc::new(AtomicBool::new(false));
        self.collection_runs().insert(id, Arc::clone(&cancel));
        let app = self.clone();
        self.inner.runtime.spawn(async move {
            for flow in flows {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let result = app.run_flow(&flow, &context, 0, Some(id), &cancel).await;
                // Nobody listening is fine: then nobody wants it.
                let _ = app.inner.events.send(AppEvent::FlowFinished {
                    collection_run_id: id,
                    result,
                });
            }
            app.collection_runs().remove(&id);
            let cancelled = cancel.load(Ordering::Relaxed);
            let _ = app.inner.events.send(AppEvent::CollectionRunFinished {
                collection_run_id: id,
                stopped: cancelled.then_some(RunStop::Cancelled),
            });
        });
        Ok(CommandAck::CollectionRunStarted {
            collection_run_id: id,
            total,
        })
    }

    async fn run_flow(
        &self,
        flow: &FlowFile,
        context: &SendContext,
        retries: u32,
        run: Option<CollectionRunId>,
        cancel: &Arc<AtomicBool>,
    ) -> FlowResult {
        let done = Arc::new(Mutex::new(Done::default()));
        let error = match self.flow_job(flow, context, retries, cancel) {
            Err(error) => Some(error.user_text()),
            Ok(job) => {
                let host = Host {
                    app: self.clone(),
                    context: context.clone(),
                    folder: flow
                        .path
                        .parent()
                        .map_or_else(PathBuf::new, Path::to_path_buf),
                    run,
                    done: Arc::clone(&done),
                };
                let result = self.inner.scripts.run_flow(job, host).await;
                result.err().map(|error| error.flow_text())
            }
        };
        let tests = std::mem::take(&mut lock(&done).tests);
        FlowResult {
            name: flow.name.clone(),
            tests,
            error,
        }
    }

    fn flow_job(
        &self,
        flow: &FlowFile,
        context: &SendContext,
        retries: u32,
        cancel: &Arc<AtomicBool>,
    ) -> Result<FlowJob, AppError> {
        Ok(FlowJob {
            source: self.inner.store.read_text(&flow.path)?,
            variables: self.script_variables(&without_request(context))?,
            retries,
            cancel: Arc::clone(cancel),
        })
    }
}

/// All `flows`, or the one called `only`; an error if there is none.
fn chosen(mut flows: Vec<FlowFile>, only: Option<&str>) -> Result<Vec<FlowFile>, AppError> {
    if let Some(only) = only {
        flows.retain(|flow| flow.name == only);
    }
    if flows.is_empty() {
        return Err(AppError::NoFlow(only.map(ToOwned::to_owned)));
    }
    Ok(flows)
}

#[cfg(test)]
#[path = "../tests/app_flows.rs"]
mod tests;
