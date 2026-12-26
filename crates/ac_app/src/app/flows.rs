//! Running flows: TypeScript files of a collection whose tests send several
//! of its requests (see [`crate::ports::flow`]). Each request is sent as the
//! editor would send it, with its scripts; what those set with `env.set`
//! the flow sees, and the other way round.

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::App;
use super::runner::{outcome_of, outgoing_of, request_at};
use super::script_runs::script_response;
use crate::command::{CollectionRunId, CommandAck};
use crate::error::AppError;
use crate::event::AppEvent;
use crate::ports::{
    BrowserLogin, CollectionStore, FlowFile, FlowHost, FlowJob, FlowOverrides, FlowReply, FlowRow,
    FlowSend, FlowTest, HistoryStore, HttpSender, ScriptAssist, ScriptRunner, SecretVault,
    SettingsStore,
};
use crate::text::UserText;
use crate::view::{
    BodyDraft, FlowReport, FlowRequestResult, FlowResult, FlowTestResult, HeaderDraft,
    OutgoingRequest, RunStop, SendContext,
};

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
            collection_id: collection_id.to_owned(),
            request_id: None,
            environment_id: super::runner::environment_id(&opened, plan.environment.as_deref())?,
        };
        let mut report = FlowReport::default();
        for flow in chosen(opened.flows, plan.only.as_deref())? {
            let result = self
                .run_flow(&flow, &context, plan.retries, &Arc::default())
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
                let result = app.run_flow(&flow, &context, 0, &cancel).await;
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

/// What a flow has done so far.
#[derive(Debug, Default)]
struct Done {
    tests: Vec<FlowTestResult>,
    /// Requests sent and lines logged by their scripts since the last test.
    requests: Vec<FlowRequestResult>,
    logs: Vec<String>,
}

fn lock(done: &Mutex<Done>) -> MutexGuard<'_, Done> {
    // Lists that are only pushed to stay usable after a panic.
    done.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The app as a flow sees it: its collection's requests and variables.
struct Host<H, S, V, B, R, A, Y, Z> {
    app: App<H, S, V, B, R, A, Y, Z>,
    context: SendContext,
    /// Where the flow and its data files are.
    folder: PathBuf,
    done: Arc<Mutex<Done>>,
}

impl<H, S, V, B, R, A, Y, Z> FlowHost for Host<H, S, V, B, R, A, Y, Z>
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
    async fn send(&self, send: FlowSend) -> Result<FlowReply, String> {
        let flow = without_request(&self.context);
        self.app.set_runtime_variables(&flow, send.set);
        let opened = self
            .app
            .current(&self.context.collection_id)
            .map_err(|error| error.to_string())?;
        let request = request_at(&opened.collection.items, &send.path)
            .ok_or_else(|| format!("no request {:?} in this collection", send.path))?;
        let mut outgoing = outgoing_of(
            request,
            SendContext {
                request_id: Some(request.id.to_string()),
                ..self.context.clone()
            },
        );
        apply(&mut outgoing, send.overrides);
        let execution = self.app.run_with_scripts(&outgoing).await;
        let outcome = outcome_of(&execution);
        {
            let mut done = lock(&self.done);
            done.requests.push(FlowRequestResult {
                path: send.path.clone(),
                method: outgoing.method,
                outcome,
            });
            done.logs.extend(execution.logs);
        }
        let failed = |text: &UserText| format!("{:?} failed: {}", send.path, technical(text));
        if let Some(error) = &execution.script_error {
            return Err(failed(error));
        }
        let response = execution.response.map_err(|error| failed(&error))?;
        Ok(FlowReply {
            response: script_response(&response),
            variables: self
                .app
                .script_variables(&flow)
                .map_err(|error| error.to_string())?,
        })
    }

    fn data_file(&self, name: &str) -> Result<Vec<FlowRow>, String> {
        // Only files next to the flow, never a path to somewhere else.
        let mut parts = Path::new(name).components();
        let plain = matches!(
            (parts.next(), parts.next()),
            (Some(Component::Normal(_)), None)
        );
        if !plain || name.contains(['/', '\\', ':']) {
            return Err(format!(
                "{name:?} is not the name of a file next to the flow"
            ));
        }
        let rows = self.app.read_data_file(&self.folder.join(name));
        let rows = rows.map_err(|error| format!("{name:?}: {error}"))?;
        Ok(rows.into_iter().map(|row| row.values).collect())
    }

    fn test_finished(&self, test: FlowTest) {
        self.app
            .set_runtime_variables(&without_request(&self.context), test.set);
        let mut done = lock(&self.done);
        let mut logs = std::mem::take(&mut done.logs);
        logs.extend(test.logs);
        let requests = std::mem::take(&mut done.requests);
        done.tests.push(FlowTestResult {
            name: test.name,
            failure: test.failure,
            retried: test.retried,
            elapsed_ms: test.elapsed_ms,
            requests,
            logs,
        });
    }
}

/// Stands for the flow itself where variables are looked up or set: the
/// collection and the environment, but no request.
fn without_request(context: &SendContext) -> OutgoingRequest {
    OutgoingRequest {
        context: Some(context.clone()),
        ..OutgoingRequest::get("")
    }
}

/// Changes a request for one sending.
fn apply(outgoing: &mut OutgoingRequest, overrides: FlowOverrides) {
    for (name, value) in overrides.headers {
        outgoing
            .headers
            .retain(|header| !header.name.trim().eq_ignore_ascii_case(&name));
        outgoing.headers.push(HeaderDraft {
            name,
            value,
            enabled: true,
        });
    }
    if let Some(text) = overrides.body {
        match &mut outgoing.body {
            BodyDraft::Json { content } | BodyDraft::Text { content } => *content = text,
            body => *body = BodyDraft::Json { content: text },
        }
    }
    outgoing.overrides = overrides.variables;
}

/// A display text as part of an error in a script, which is never
/// translated: its details, or what it is about.
fn technical(text: &UserText) -> String {
    let kind = text.key.rsplit('.').next().unwrap_or(text.key);
    let details: Vec<&str> = text.args.values().map(String::as_str).collect();
    if details.is_empty() {
        kind.to_owned()
    } else {
        format!("{kind} ({})", details.join(", "))
    }
}

#[cfg(test)]
#[path = "../tests/app_flows.rs"]
mod tests;
