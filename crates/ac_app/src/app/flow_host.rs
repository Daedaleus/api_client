//! The app as a running flow sees it: sends requests of its collection,
//! reads data files next to it and collects what its tests did.

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::App;
use super::runner::{outcome_of, outgoing_of, request_at};
use super::script_runs::{Execution, script_response};
use crate::command::{CollectionRunId, RunId};
use crate::event::AppEvent;
use crate::ports::{
    BrowserLogin, CollectionStore, FlowEntry, FlowEvent, FlowHost, FlowOverrides, FlowReply,
    FlowRow, FlowSend, FlowTest, HistoryStore, HttpSender, ScriptAssist, ScriptRunner, SecretVault,
    SettingsStore,
};
use crate::text::UserText;
use crate::view::{
    BodyDraft, FlowRequestResult, FlowTestResult, FlowTimelineEntry, FlowTimelineEvent,
    HeaderDraft, OutgoingRequest, SendContext,
};

/// What a flow has done so far.
#[derive(Debug, Default)]
pub(super) struct Done {
    pub tests: Vec<FlowTestResult>,
    /// What came of each `send` since the last test; `None` if there was no
    /// such request.
    sent: Vec<Option<Sent>>,
}

/// A request of a flow.
#[derive(Debug)]
struct Sent {
    result: FlowRequestResult,
    /// Lines its scripts logged.
    logs: Vec<String>,
}

pub(super) fn lock(done: &Mutex<Done>) -> MutexGuard<'_, Done> {
    // Lists that are only pushed to stay usable after a panic.
    done.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The app as a flow sees it: its collection's requests and variables.
pub(super) struct Host<H, S, V, B, R, A, Y, Z> {
    pub app: App<H, S, V, B, R, A, Y, Z>,
    pub context: SendContext,
    /// Where the flow and its data files are.
    pub folder: PathBuf,
    /// The run in the app that wants to see each response, if any.
    pub run: Option<CollectionRunId>,
    pub done: Arc<Mutex<Done>>,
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
        let path = send.path.clone();
        let (request, reply) = match self.outgoing(send) {
            Err(message) => (None, Err(message)),
            Ok(outgoing) => {
                let execution = self.app.run_with_scripts(&outgoing).await;
                let reply = self.reply(&path, &execution);
                (Some(self.sent(path, outgoing, execution)), reply)
            }
        };
        lock(&self.done).sent.push(request);
        reply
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
        let sent = std::mem::take(&mut done.sent);
        done.tests.push(FlowTestResult {
            name: test.name,
            failure: test.failure,
            retried: test.retried,
            elapsed_ms: test.elapsed_ms,
            timeline: timeline(test.timeline, sent),
        });
    }
}

impl<H, S, V, B, R, A, Y, Z> Host<H, S, V, B, R, A, Y, Z>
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
    /// The request a `send` means, with its changes.
    fn outgoing(&self, send: FlowSend) -> Result<OutgoingRequest, String> {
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
        Ok(outgoing)
    }

    /// What the flow gets back.
    fn reply(&self, path: &str, execution: &Execution) -> Result<FlowReply, String> {
        let failed = |text: &UserText| format!("{path:?} failed: {}", technical(text));
        if let Some(error) = &execution.script_error {
            return Err(failed(error));
        }
        let response = execution.response.as_ref().map_err(failed)?;
        Ok(FlowReply {
            response: script_response(response),
            variables: self
                .app
                .script_variables(&without_request(&self.context))
                .map_err(|error| error.to_string())?,
        })
    }

    /// The request for the timeline; in the app its response is kept and
    /// reported, like one of a collection run.
    fn sent(&self, path: String, outgoing: OutgoingRequest, execution: Execution) -> Sent {
        let outcome = outcome_of(&execution);
        let logs = execution.logs.clone();
        let run_id = self.run.map(|collection_run_id| {
            let app = &self.app;
            let run_id = RunId(app.inner.next_run.fetch_add(1, Ordering::Relaxed));
            if let Ok(response) = &execution.response {
                app.keep_response(run_id, response.clone());
            }
            // Nobody listening is fine: then nobody wants it.
            let _ = app.inner.events.send(AppEvent::FlowRequestSent {
                collection_run_id,
                run_id,
                request_id: outgoing
                    .context
                    .and_then(|context| context.request_id)
                    .unwrap_or_default(),
                outcome: execution.into_view(),
            });
            run_id
        });
        Sent {
            result: FlowRequestResult {
                path,
                method: outgoing.method,
                outcome,
                run_id,
            },
            logs,
        }
    }
}

/// The test's timeline with the requests that were `sent`, each followed by
/// what its scripts logged.
fn timeline(entries: Vec<FlowEntry>, sent: Vec<Option<Sent>>) -> Vec<FlowTimelineEntry> {
    let mut sent = sent.into_iter();
    let mut timeline = Vec::with_capacity(entries.len());
    for entry in entries {
        let mut logs = Vec::new();
        let event = match entry.event {
            FlowEvent::Step { name, failure } => FlowTimelineEvent::Step { name, failure },
            FlowEvent::Check { text, passed } => FlowTimelineEvent::Check { text, passed },
            FlowEvent::Log { text } => FlowTimelineEvent::Log { text },
            FlowEvent::Retry { attempt } => FlowTimelineEvent::Retry { attempt },
            FlowEvent::Request => {
                let Some(request) = sent.next().flatten() else {
                    continue;
                };
                logs = request.logs;
                FlowTimelineEvent::Request {
                    request: request.result,
                }
            }
        };
        let (depth, start_ms) = (entry.depth, entry.start_ms);
        timeline.push(FlowTimelineEntry {
            depth,
            start_ms,
            elapsed_ms: entry.elapsed_ms,
            event,
        });
        timeline.extend(logs.into_iter().map(|text| FlowTimelineEntry {
            depth: depth + 1,
            start_ms,
            elapsed_ms: 0,
            event: FlowTimelineEvent::Log { text },
        }));
    }
    timeline
}

/// Stands for the flow itself where variables are looked up or set: the
/// collection and the environment, but no request.
pub(super) fn without_request(context: &SendContext) -> OutgoingRequest {
    OutgoingRequest {
        context: Some(context.clone()),
        ..OutgoingRequest::get("")
    }
}

/// Changes a request for one sending.
pub(super) fn apply(outgoing: &mut OutgoingRequest, overrides: FlowOverrides) {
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
pub(super) fn technical(text: &UserText) -> String {
    let kind = text.key.rsplit('.').next().unwrap_or(text.key);
    let details: Vec<&str> = text.args.values().map(String::as_str).collect();
    if details.is_empty() {
        kind.to_owned()
    } else {
        format!("{kind} ({})", details.join(", "))
    }
}
