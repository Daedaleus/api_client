//! Running the requests of a collection one after another, as the runner in
//! the app and the command line runner in CI do: in tree order, with an
//! environment, each request sent exactly as the editor would send it.
//!
//! A run has one or more iterations; each can take its variables from a row
//! of a data file (CSV or JSON, see `cdog_interchange::data_file`). Data
//! variables override the collection's, the environment's, the folders' and
//! the request's own; variables set by scripts still win over them.

use std::ops::Range;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cdog_domain::collection::{Item, ItemId, Request};
use cdog_domain::environment_tree::{self, NotFound};
use cdog_interchange::data_file::{DataFormat, DataRow, parse_data_file};

use super::App;
use super::script_runs::Execution;
use crate::error::{AppError, EnvironmentTreeError};
use crate::ports::{
    BrowserLogin, CollectionStore, HttpSender, OpenedCollection, ScriptRunner, SecretVault,
};
use crate::ports::{HistoryStore, ScriptAssist, SettingsStore};
use crate::view::schema_test;
use crate::view::{
    OutgoingRequest, RequestDraft, RunReport, RunResult, RunResultOutcome, RunStop, SendContext,
    TestResultView, VariableDraft,
};

/// Which requests to run, and how.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunPlan {
    /// Name of the environment to use, if any.
    pub environment: Option<String>,
    /// Only the folder or request at this path of names (`Auth/Login`);
    /// all requests if `None`.
    pub only: Option<String>,
    /// Only this folder or request (wins over `only`).
    pub only_item: Option<ItemId>,
    /// How often to run the requests; `None`: once per data row, at least
    /// once. With more iterations than rows the last row is used again.
    pub iterations: Option<u32>,
    /// Only this iteration (from 1), if the run has that many.
    pub only_iteration: Option<u32>,
    /// Variables per iteration, from a data file.
    pub data: Vec<DataRow>,
    /// Pause between two requests.
    pub delay: Duration,
    /// Stop after the first request that did not pass.
    pub stop_on_failure: bool,
    /// A status of 400 or more does not count as failed.
    pub allow_error_status: bool,
    /// Responses must keep to the description the collection was imported
    /// from.
    pub check_schema: bool,
}

impl RunPlan {
    /// How many iterations the run has.
    #[must_use]
    pub fn iteration_count(&self) -> u32 {
        self.iterations
            .unwrap_or_else(|| u32::try_from(self.data.len()).unwrap_or(u32::MAX))
            .max(1)
    }

    /// The iterations to run, from 0.
    pub(super) fn iterations_to_run(&self) -> Range<u32> {
        let count = self.iteration_count();
        match self.only_iteration {
            None => 0..count,
            Some(number) => number.saturating_sub(1).min(count)..number.min(count),
        }
    }

    /// The data row of `iteration` (from 0), if there is data.
    fn row(&self, iteration: u32) -> Option<&DataRow> {
        let index = usize::try_from(iteration).unwrap_or(usize::MAX);
        self.data.get(index).or_else(|| self.data.last())
    }
}

/// A run checked before it starts: what to send, and where.
#[derive(Debug, Clone)]
pub(super) struct PreparedRun {
    collection_id: String,
    environment_id: Option<String>,
    /// The requests in order, each with its path of names.
    requests: Vec<(Vec<String>, Request)>,
}

impl PreparedRun {
    /// How many requests one iteration sends.
    pub(super) fn len(&self) -> usize {
        self.requests.len()
    }
}

/// How often a pause looks whether the run was cancelled.
const CANCEL_CHECK: Duration = Duration::from_millis(50);

impl<
    H: HttpSender,
    S: CollectionStore,
    V: SecretVault,
    B: BrowserLogin,
    R: ScriptRunner,
    A: ScriptAssist,
    Y: HistoryStore,
    Z: SettingsStore,
> App<H, S, V, B, R, A, Y, Z>
{
    /// The rows of a data file (`.csv` or `.json`) for [`RunPlan::data`].
    ///
    /// # Errors
    /// If the file cannot be read, has another extension or is not a valid
    /// data file.
    pub fn read_data_file(&self, file: &Path) -> Result<Vec<DataRow>, AppError> {
        let format = DataFormat::of(file)
            .ok_or_else(|| AppError::DataFileFormat(file.display().to_string()))?;
        let text = self.inner.store.read_text(file)?;
        Ok(parse_data_file(format, &text)?)
    }

    /// Runs the requests of an open collection one after another and
    /// reports what happened (see [`App::run_watched`]).
    ///
    /// # Errors
    /// As [`App::run_watched`].
    pub async fn run(&self, collection_id: &str, plan: &RunPlan) -> Result<RunReport, AppError> {
        self.run_watched(collection_id, plan, |_| {}, &AtomicBool::new(false))
            .await
    }

    /// Runs the requests of an open collection one after another, telling
    /// `on_result` about each result as it comes, until done, until a
    /// request fails (if `plan.stop_on_failure`) or until `cancel` is set.
    /// Requests that cannot be sent (an unknown variable, say) are reported
    /// as failed; the run goes on.
    ///
    /// # Errors
    /// If the collection is not open, the environment does not exist or
    /// nothing matches `plan.only`.
    pub async fn run_watched(
        &self,
        collection_id: &str,
        plan: &RunPlan,
        mut on_result: impl FnMut(&RunResult) + Send,
        cancel: &AtomicBool,
    ) -> Result<RunReport, AppError> {
        let prepared = self.prepare_run(collection_id, plan)?;
        Ok(self
            .run_prepared(&prepared, plan, |result, _, _| on_result(result), cancel)
            .await)
    }

    /// Checks a run before it starts: the collection, the environment and
    /// what to run.
    pub(super) fn prepare_run(
        &self,
        collection_id: &str,
        plan: &RunPlan,
    ) -> Result<PreparedRun, AppError> {
        let opened = self.current(collection_id)?;
        let environment_id = environment_id(&opened, plan.environment.as_deref())?;
        let requests = selected(&opened.collection.items, plan)?
            .into_iter()
            .map(|(path, request)| (path, request.clone()))
            .collect();
        Ok(PreparedRun {
            collection_id: collection_id.to_owned(),
            environment_id,
            requests,
        })
    }

    /// Runs a checked run (see [`App::run_watched`]); `on_result` also gets
    /// what was sent and received.
    pub(super) async fn run_prepared(
        &self,
        run: &PreparedRun,
        plan: &RunPlan,
        mut on_result: impl FnMut(&RunResult, &Request, Execution) + Send,
        cancel: &AtomicBool,
    ) -> RunReport {
        let mut results = Vec::new();
        let mut stopped = None;
        'iterations: for iteration in plan.iterations_to_run() {
            for (path, request) in &run.requests {
                if !results.is_empty() && !pause(plan.delay, cancel).await
                    || cancel.load(Ordering::Relaxed)
                {
                    stopped = Some(RunStop::Cancelled);
                    break 'iterations;
                }
                let context = SendContext {
                    session: None,
                    collection_id: run.collection_id.clone(),
                    request_id: Some(request.id.to_string()),
                    environment_id: run.environment_id.clone(),
                };
                let (mut result, execution) = self
                    .run_one(path, request, context, plan.row(iteration), iteration + 1)
                    .await;
                if plan.check_schema {
                    result
                        .tests
                        .extend(execution.schema.as_ref().map(schema_test));
                }
                on_result(&result, request, execution);
                let failed = !result.passed(!plan.allow_error_status);
                results.push(result);
                if failed && plan.stop_on_failure {
                    stopped = Some(RunStop::Failure);
                    break 'iterations;
                }
            }
        }
        RunReport { results, stopped }
    }

    /// Sends one request of a run, with the variables of its data row.
    pub(super) async fn run_one(
        &self,
        path: &[String],
        request: &Request,
        context: SendContext,
        row: Option<&DataRow>,
        iteration: u32,
    ) -> (RunResult, Execution) {
        let mut outgoing = outgoing_of(request, context);
        if let Some(row) = row {
            with_data(&mut outgoing.variables, row);
        }
        let execution = self.run_with_scripts(&outgoing).await;
        let result = RunResult {
            iteration,
            path: path.to_vec(),
            method: outgoing.method,
            outcome: outcome_of(&execution),
            tests: execution
                .tests
                .iter()
                .map(TestResultView::from_result)
                .collect(),
        };
        (result, execution)
    }
}

/// The id of the environment `name` (or `Outer/Inner`), if one is wanted.
pub(super) fn environment_id(
    opened: &OpenedCollection,
    name: Option<&str>,
) -> Result<Option<String>, AppError> {
    let Some(name) = name else {
        return Ok(None);
    };
    match environment_tree::find(&opened.environments, name) {
        Ok(environment) => Ok(Some(environment.id.to_string())),
        Err(NotFound::Unknown) => Err(AppError::UnknownEnvironment(name.to_owned())),
        Err(NotFound::Ambiguous(paths)) => Err(EnvironmentTreeError::Ambiguous {
            name: name.to_owned(),
            paths,
        }
        .into()),
    }
}

/// The saved `request` as the editor would send it.
pub(super) fn outgoing_of(request: &Request, context: SendContext) -> OutgoingRequest {
    let draft = RequestDraft::from_request(request, false);
    OutgoingRequest {
        method: draft.method,
        url: draft.url,
        headers: draft.headers,
        body: draft.body,
        variables: draft.variables,
        auth: draft.auth,
        certificate_check: draft.certificate_check,
        transport: draft.transport,
        scripts: draft.scripts,
        path_params: draft.path_params,
        context: Some(context),
        overrides: Vec::new(),
    }
}

/// How a request ended. A failing post-response script fails it, as a
/// failing test would.
pub(super) fn outcome_of(execution: &Execution) -> RunResultOutcome {
    match (&execution.response, &execution.script_error) {
        (Err(error), _) | (Ok(_), Some(error)) => RunResultOutcome::Failed {
            error: error.clone(),
        },
        (Ok(response), None) => RunResultOutcome::Response {
            status: response.status.as_u16(),
            elapsed_ms: u64::try_from(response.elapsed.as_millis()).unwrap_or(u64::MAX),
        },
    }
}

/// The request at `path` (names joined with `/`); the first in tree order
/// if several have it.
pub(super) fn request_at<'a>(items: &'a [Item], path: &str) -> Option<&'a Request> {
    let mut requests = Vec::new();
    collect(items, &mut Vec::new(), &mut requests);
    requests
        .into_iter()
        .find(|(names, _)| names.join("/") == path)
        .map(|(_, request)| request)
}

/// The requests of `items` to run, each with its path of names: all, or
/// those in the folder or request `plan.only_item`, or at the path
/// `plan.only`.
pub(super) fn selected<'a>(
    items: &'a [Item],
    plan: &RunPlan,
) -> Result<Vec<(Vec<String>, &'a Request)>, AppError> {
    let mut requests = Vec::new();
    if let Some(id) = plan.only_item {
        let (item, mut path) = find(items, id, &mut Vec::new()).ok_or(AppError::UnknownItem)?;
        path.pop();
        collect(std::slice::from_ref(item), &mut path, &mut requests);
        return Ok(requests);
    }
    collect(items, &mut Vec::new(), &mut requests);
    if let Some(only) = &plan.only {
        let wanted: Vec<&str> = only.split('/').filter(|name| !name.is_empty()).collect();
        requests.retain(|(path, _)| {
            path.iter()
                .map(String::as_str)
                .take(wanted.len())
                .eq(wanted.iter().copied())
        });
        if requests.is_empty() {
            return Err(AppError::NothingToRun(only.clone()));
        }
    }
    Ok(requests)
}

/// The path of names to the item `id`, its own name last.
pub(super) fn path_of(items: &[Item], id: ItemId) -> Option<Vec<String>> {
    find(items, id, &mut Vec::new()).map(|(_, path)| path)
}

/// The item `id` in `items` with its path of names (its own name last).
fn find<'a>(
    items: &'a [Item],
    id: ItemId,
    path: &mut Vec<String>,
) -> Option<(&'a Item, Vec<String>)> {
    for item in items {
        path.push(item.name().to_owned());
        if item.id() == id {
            return Some((item, path.clone()));
        }
        if let Item::Folder(folder) = item
            && let Some(found) = find(&folder.items, id, path)
        {
            return Some(found);
        }
        path.pop();
    }
    None
}

/// The requests of `items` in tree order, each with its path of names.
fn collect<'a>(
    items: &'a [Item],
    path: &mut Vec<String>,
    out: &mut Vec<(Vec<String>, &'a Request)>,
) {
    for item in items {
        path.push(item.name().to_owned());
        match item {
            Item::Request(request) => out.push((path.clone(), request)),
            Item::Folder(folder) => collect(&folder.items, path, out),
        }
        path.pop();
    }
}

/// The request's variables with the data row's on top: a variable of the
/// same name takes the row's value, others are added.
fn with_data(variables: &mut Vec<VariableDraft>, row: &DataRow) {
    for (name, value) in &row.values {
        // The last of several same-named rows wins when sending, so the
        // row's value goes to every one of them.
        let mut found = false;
        for variable in variables
            .iter_mut()
            .filter(|variable| variable.name == *name)
        {
            variable.value.clone_from(value);
            variable.enabled = true;
            // The row decides, also with an empty value; it is no secret.
            variable.secret = false;
            found = true;
        }
        if !found {
            variables.push(VariableDraft {
                name: name.clone(),
                value: value.clone(),
                enabled: true,
                secret: false,
            });
        }
    }
}

/// Waits `delay`; false if the run was cancelled meanwhile.
pub(super) async fn pause(delay: Duration, cancel: &AtomicBool) -> bool {
    let mut left = delay;
    while !left.is_zero() {
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        let step = left.min(CANCEL_CHECK);
        tokio::time::sleep(step).await;
        left -= step;
    }
    !cancel.load(Ordering::Relaxed)
}

#[cfg(test)]
#[path = "../tests/app_runner.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/app_runner_iterations.rs"]
mod iteration_tests;
