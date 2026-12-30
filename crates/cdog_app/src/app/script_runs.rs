//! A run with the request's scripts: the pre-request script may change the
//! request and set variables, then the request is sent, then the
//! post-response script reads the response and may set variables.
//!
//! The scripts of the collection and the folders around the request run
//! too: before sending from the outside in (collection, outer folders,
//! inner folders, request), after the response from the inside out. Each
//! sees what the ones before changed and set.
//!
//! Variables set by scripts live in memory only, per collection, and are
//! the strongest of all (`cdog_domain::scope`); they are never written to
//! disk, so a token a script stores cannot end up in git.

use std::collections::BTreeMap;
use std::sync::PoisonError;

use cdog_domain::environment::Variable;
use cdog_domain::exchange::{ResolvedRequest, Response};
use cdog_domain::script::{ScriptPhase, Scripts};

use super::App;
use super::collections::item_id_from;
use super::environments::own_variables;
use super::runs::scope;
use crate::error::AppError;
use crate::ports::{
    BrowserLogin, CollectionStore, HistoryStore, HttpSender, ScriptAssist, ScriptJob,
    ScriptRequest, ScriptResponse, ScriptRunner, SecretVault, SettingsStore, TestResult,
};
use crate::resolve::Prepared;
use crate::text::UserText;
use crate::view::{
    BodyDraft, HeaderDraft, OutgoingRequest, ResponseView, RunOutcomeView, SchemaCheck,
    SchemaCheckView, SendContext, TestResultView,
};

/// Variables set by scripts, per open collection (`None`: requests outside
/// any collection).
pub(super) type RuntimeVariables = BTreeMap<Option<String>, BTreeMap<String, String>>;

/// The scripts of one owner in a run.
#[derive(Debug, Clone)]
pub(super) struct ScriptStep {
    /// The folder's or collection's name; `None` for the request's own.
    pub owner: Option<String>,
    /// Its scripts.
    pub scripts: Scripts,
}

/// What a run produced.
#[derive(Debug)]
pub(super) struct Execution {
    /// The response, or why there is none.
    pub response: Result<Response, UserText>,
    /// Lines the scripts logged.
    pub logs: Vec<String>,
    /// Why the post-response script failed (the response is still shown).
    pub script_error: Option<UserText>,
    /// Tests of both scripts, in order.
    pub tests: Vec<TestResult>,
    /// The response compared with the imported description, if that says
    /// something about it.
    pub schema: Option<SchemaCheck>,
}

impl Execution {
    fn failed(error: UserText, logs: Vec<String>, tests: Vec<TestResult>) -> Self {
        Self {
            response: Err(error),
            logs,
            script_error: None,
            tests,
            schema: None,
        }
    }

    /// The run as the UI shows it.
    pub(super) fn into_view(self) -> RunOutcomeView {
        match self.response {
            Ok(response) => {
                let mut view = ResponseView::from_response(&response);
                view.schema = self.schema.as_ref().map(SchemaCheckView::new);
                view.logs = self.logs;
                view.script_error = self.script_error;
                view.tests = self.tests.iter().map(TestResultView::from_result).collect();
                RunOutcomeView::Completed(view)
            }
            Err(error) => RunOutcomeView::Failed {
                error,
                logs: self.logs,
                tests: self.tests.iter().map(TestResultView::from_result).collect(),
            },
        }
    }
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
    /// Runs `outgoing` with its scripts and those around it.
    pub(super) async fn run_with_scripts(&self, outgoing: &OutgoingRequest) -> Execution {
        match self.script_steps(outgoing) {
            Ok(steps) => self.run_with_steps(outgoing, &steps, None).await,
            Err(error) => Execution::failed(error.user_text(), Vec::new(), Vec::new()),
        }
    }

    /// The scripts that run for `outgoing`, outermost first: the
    /// collection's, its folders' (see `Collection::scripts_around`), then
    /// the request's own. Owners without scripts are left out.
    pub(super) fn script_steps(
        &self,
        outgoing: &OutgoingRequest,
    ) -> Result<Vec<ScriptStep>, AppError> {
        let mut steps = Vec::new();
        if let Some(context) = &outgoing.context {
            let opened = self.current(&context.collection_id)?;
            let collection = &opened.collection;
            let around = match context.request_id.as_deref() {
                Some(id) => collection.scripts_around(item_id_from(id)?),
                None => std::iter::once((collection.name.as_str(), &collection.scripts))
                    .filter(|(_, scripts)| !scripts.is_empty())
                    .collect(),
            };
            steps.extend(around.into_iter().map(|(owner, scripts)| ScriptStep {
                owner: Some(owner.to_owned()),
                scripts: scripts.clone(),
            }));
        }
        let own = outgoing.scripts.to_scripts();
        if !own.is_empty() {
            steps.push(ScriptStep {
                owner: None,
                scripts: own,
            });
        }
        Ok(steps)
    }

    /// Runs `outgoing` with the scripts of `steps`. `prepared` is the
    /// request already checked when no step has a pre-request script.
    pub(super) async fn run_with_steps(
        &self,
        outgoing: &OutgoingRequest,
        steps: &[ScriptStep],
        prepared: Option<Prepared>,
    ) -> Execution {
        self.execute_steps(outgoing, steps, prepared, true).await
    }

    /// Like [`Self::run_with_scripts`], but not added to the history.
    pub(super) async fn run_unrecorded(&self, outgoing: &OutgoingRequest) -> Execution {
        match self.script_steps(outgoing) {
            Ok(steps) => self.execute_steps(outgoing, &steps, None, false).await,
            Err(error) => Execution::failed(error.user_text(), Vec::new(), Vec::new()),
        }
    }

    async fn execute_steps(
        &self,
        outgoing: &OutgoingRequest,
        steps: &[ScriptStep],
        prepared: Option<Prepared>,
        record: bool,
    ) -> Execution {
        let mut logs = Vec::new();
        let mut tests = Vec::new();
        let mut outgoing = outgoing.clone();
        for step in steps {
            let Some(source) = step.scripts.get(ScriptPhase::PreRequest) else {
                continue;
            };
            let job = match self.job(&outgoing, ScriptPhase::PreRequest, source) {
                Ok(job) => job,
                Err(error) => return Execution::failed(error.user_text(), logs, tests),
            };
            match self.inner.scripts.run(job).await {
                Ok(outcome) => {
                    apply(&mut outgoing, outcome.request);
                    self.set_runtime_variables(&outgoing, outcome.variables);
                    logs.extend(outcome.logs);
                    tests.extend(outcome.tests);
                }
                Err(error) => {
                    let text = error.user_text_of(ScriptPhase::PreRequest, step.owner.as_deref());
                    return Execution::failed(text, logs, tests);
                }
            }
        }
        let prepared = match prepared.map_or_else(|| self.prepare(&outgoing), Ok) {
            Ok(prepared) => prepared,
            Err(error) => return Execution::failed(error.user_text(), logs, tests),
        };
        let sent = prepared.request.clone();
        let masking = prepared.masking.clone();
        let uses_cookies = prepared.cookies.is_some();
        let response = self.inner.send(prepared).await;
        if uses_cookies {
            self.keep_cookies(collection_of(&outgoing).as_deref());
        }
        if record {
            self.record_history(&outgoing, &sent, &response, &masking);
        }
        let mut script_error = None;
        if let Ok(received) = &response {
            for step in steps.iter().rev() {
                let Some(source) = step.scripts.get(ScriptPhase::PostResponse) else {
                    continue;
                };
                let job = self
                    .job(&outgoing, ScriptPhase::PostResponse, source)
                    .map(|mut job| {
                        job.request = sent_request(&sent);
                        job.response = Some(script_response(received));
                        job
                    });
                let job = match job {
                    Ok(job) => job,
                    Err(error) => {
                        script_error = Some(error.user_text());
                        break;
                    }
                };
                match self.inner.scripts.run(job).await {
                    Ok(outcome) => {
                        self.set_runtime_variables(&outgoing, outcome.variables);
                        logs.extend(outcome.logs);
                        tests.extend(outcome.tests);
                    }
                    Err(error) => {
                        let owner = step.owner.as_deref();
                        script_error = Some(error.user_text_of(ScriptPhase::PostResponse, owner));
                        break;
                    }
                }
            }
        }
        let schema = response
            .as_ref()
            .ok()
            .and_then(|received| self.check_schema(&outgoing, received));
        Execution {
            response,
            logs,
            script_error,
            tests,
            schema,
        }
    }

    /// Compares a response with the description the request was imported
    /// from; `None` if that says nothing about it.
    fn check_schema(&self, outgoing: &OutgoingRequest, received: &Response) -> Option<SchemaCheck> {
        let context = outgoing.context.as_ref()?;
        let request = item_id_from(context.request_id.as_deref()?).ok()?;
        let root = self
            .root_of(item_id_from(&context.collection_id).ok()?)
            .ok()?;
        match self.inner.store.contract(&root) {
            Ok(contract) => contract?
                .check(request, received.status.as_u16(), &received.body)
                .map(Ok),
            Err(error) => Some(Err(AppError::from(error).user_text())),
        }
    }

    /// A script job for `outgoing`: the request as entered and every
    /// variable that applies.
    fn job(
        &self,
        outgoing: &OutgoingRequest,
        phase: ScriptPhase,
        source: &str,
    ) -> Result<ScriptJob, AppError> {
        Ok(ScriptJob {
            phase,
            source: source.to_owned(),
            request: entered_request(outgoing),
            response: None,
            variables: self.script_variables(outgoing)?,
        })
    }

    /// Every variable that applies to `outgoing`, by name.
    pub(super) fn script_variables(
        &self,
        outgoing: &OutgoingRequest,
    ) -> Result<Vec<(String, String)>, AppError> {
        let context = self.context(outgoing.context.as_ref())?;
        let own = own_variables(context.as_ref(), &outgoing.variables);
        let runtime = self.runtime_variables(outgoing);
        let mut variables: Vec<(String, String)> = scope(context.as_ref(), &own, &runtime)
            .values()
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        variables.sort();
        Ok(variables)
    }

    /// The variables scripts set for the collection of `outgoing`, and those
    /// a flow gives for this sending.
    pub(super) fn runtime_variables(&self, outgoing: &OutgoingRequest) -> Vec<Variable> {
        let all = self
            .inner
            .runtime_variables
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut values = all
            .get(&collection_of(outgoing))
            .cloned()
            .unwrap_or_default();
        values.extend(outgoing.overrides.iter().cloned());
        values
            .iter()
            .map(|(name, value)| Variable::plain(name, value))
            .collect()
    }

    pub(super) fn set_runtime_variables(
        &self,
        outgoing: &OutgoingRequest,
        set: Vec<(String, String)>,
    ) {
        if set.is_empty() {
            return;
        }
        let mut all = self
            .inner
            .runtime_variables
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        all.entry(collection_of(outgoing)).or_default().extend(set);
    }

    /// Forgets what scripts set for a collection (when it is closed) or a
    /// session, by its [`SendContext::state_key`].
    pub(super) fn forget_runtime_variables(&self, state_key: &str) {
        self.inner
            .runtime_variables
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&Some(state_key.to_owned()));
    }
}

fn collection_of(outgoing: &OutgoingRequest) -> Option<String> {
    outgoing.context.as_ref().map(SendContext::state_key)
}

/// The request as entered, for the pre-request script.
fn entered_request(outgoing: &OutgoingRequest) -> ScriptRequest {
    ScriptRequest {
        method: outgoing.method.clone(),
        url: outgoing.url.clone(),
        headers: outgoing
            .headers
            .iter()
            .filter(|header| header.enabled && !header.name.trim().is_empty())
            .map(|header| (header.name.clone(), header.value.clone()))
            .collect(),
        body: match &outgoing.body {
            BodyDraft::Json { content } | BodyDraft::Text { content } => Some(content.clone()),
            _ => None,
        },
    }
}

/// Takes over what the pre-request script changed.
fn apply(outgoing: &mut OutgoingRequest, request: ScriptRequest) {
    outgoing.method = request.method;
    outgoing.url = request.url;
    outgoing.headers = request
        .headers
        .into_iter()
        .map(|(name, value)| HeaderDraft {
            name,
            value,
            enabled: true,
        })
        .collect();
    if let (Some(text), BodyDraft::Json { content } | BodyDraft::Text { content }) =
        (request.body, &mut outgoing.body)
    {
        *content = text;
    }
}

/// The request as sent, for the post-response script.
fn sent_request(request: &ResolvedRequest) -> ScriptRequest {
    ScriptRequest {
        method: request.method.as_str().to_owned(),
        url: request.url.to_string(),
        headers: request
            .headers
            .iter()
            .map(|header| (header.name.clone(), header.value.clone()))
            .collect(),
        body: request
            .body_bytes()
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned()),
    }
}

pub(super) fn script_response(response: &Response) -> ScriptResponse {
    ScriptResponse {
        status: response.status.as_u16(),
        headers: response
            .headers
            .iter()
            .map(|header| (header.name.clone(), header.value.clone()))
            .collect(),
        body: String::from_utf8_lossy(&response.body).into_owned(),
        time_ms: u64::try_from(response.elapsed.as_millis()).unwrap_or(u64::MAX),
    }
}

#[cfg(test)]
#[path = "../tests/app_scripts.rs"]
mod tests;
