//! Comparing roles: the same requests sent with one environment after the
//! other (`DEV/Customer`, `DEV/Guest`), and checking the status each role
//! is expected to get.
//!
//! Every role starts from nothing: cookies and variables that scripts set
//! are its own and gone afterwards. Otherwise the token of one role would
//! be sent as the next one, and the comparison would show no difference
//! where there is one. What a role needs first, e.g. a login, is sent
//! before its other requests.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cdog_domain::access::{ExpectedAccess, ExpectedStatus};
use cdog_domain::collection::{Body, ItemId, Request};
use cdog_domain::environment_tree;
use cdog_domain::protocol::HttpMethod;

use super::App;
use super::collections::item_id_from;
use super::runner::{RunPlan, environment_id, path_of, pause, selected};
use super::script_runs::Execution;
use crate::command::{CollectionRunId, CommandAck, QueryResult, RunId};
use crate::error::AppError;
use crate::event::AppEvent;
use crate::ports::{BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretVault};
use crate::ports::{HistoryStore, OpenedCollection, ScriptAssist, SettingsStore};
use crate::view::{
    AccessReport, AccessResult, ComparisonSettings, ExpectedAccessView, ExpectedStatusView,
    RunResult, RunStop, SendContext,
};

/// Which expectations to check, and how.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccessPlan {
    /// Names of the environments; all with expectations if empty.
    pub environments: Vec<String>,
    /// Only the folder or request at this path of names.
    pub only: Option<String>,
    /// Pause between two requests.
    pub delay: Duration,
}

/// One request to send as a role.
#[derive(Debug, Clone)]
struct Step {
    path: Vec<String>,
    request: Request,
    /// Sent first, e.g. a login.
    before: bool,
}

/// What to send with one environment.
#[derive(Debug, Clone)]
struct Role {
    environment: ItemId,
    steps: Vec<Step>,
}

/// Methods that do not change anything (RFC 9110, 9.2.1).
fn only_reads(request: &Request) -> bool {
    // Calls that are always posted (gRPC, GraphQL) have a body.
    matches!(
        request.method,
        HttpMethod::Get | HttpMethod::Head | HttpMethod::Options
    ) && request.body == Body::None
}

fn steps(opened: &OpenedCollection, plan: &RunPlan, before: bool) -> Result<Vec<Step>, AppError> {
    let step = |(path, request): (Vec<String>, &Request)| Step {
        path,
        request: request.clone(),
        before,
    };
    Ok(selected(&opened.collection.items, plan)?
        .into_iter()
        .map(step)
        .collect())
}

/// The requests to send first; none if the recorded one is gone.
fn steps_before(opened: &OpenedCollection, item: Option<ItemId>) -> Result<Vec<Step>, AppError> {
    let Some(item) = item else {
        return Ok(Vec::new());
    };
    let plan = RunPlan {
        only_item: Some(item),
        ..RunPlan::default()
    };
    steps(opened, &plan, true)
}

/// `before` and then those of `steps` that are not in it.
fn after(before: &[Step], steps: impl Iterator<Item = Step>) -> Vec<Step> {
    let first = |step: &Step| before.iter().any(|sent| sent.request.id == step.request.id);
    let mut all = before.to_vec();
    all.extend(steps.filter(|step| !first(step)));
    all
}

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
    /// Starts sending requests as several roles in the background.
    pub(super) fn start_comparison(
        &self,
        collection_id: &str,
        settings: &ComparisonSettings,
    ) -> Result<CommandAck, AppError> {
        let opened = self.current(collection_id)?;
        let before = settings
            .before_id
            .as_deref()
            .map(item_id_from)
            .transpose()?;
        let before = steps_before(&opened, before)?;
        let plan = RunPlan {
            only_item: match &settings.item_id {
                Some(id) if *id != opened.collection.id.to_string() => Some(item_id_from(id)?),
                _ => None,
            },
            ..RunPlan::default()
        };
        let mut wanted = steps(&opened, &plan, false)?;
        wanted.retain(|step| !settings.read_only || only_reads(&step.request));
        let wanted = after(&before, wanted.into_iter());
        let roles = settings
            .environment_ids
            .iter()
            .map(|id| {
                let environment = item_id_from(id)?;
                if environment_tree::path(&opened.environments, environment).is_empty() {
                    return Err(AppError::UnknownItem);
                }
                Ok(Role {
                    environment,
                    steps: wanted.clone(),
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        let total = roles.iter().map(|role| role.steps.len()).sum::<usize>();
        let id = CollectionRunId(self.inner.next_run.fetch_add(1, Ordering::Relaxed));
        let cancel = Arc::new(AtomicBool::new(false));
        self.collection_runs().insert(id, Arc::clone(&cancel));
        let (app, collection_id) = (self.clone(), collection_id.to_owned());
        let delay = Duration::from_millis(settings.delay_ms.into());
        self.inner.runtime.spawn(async move {
            let on_result = |role: &Role, step: &Step, result: RunResult, execution: Execution| {
                app.report_comparison(id, role, step, result, execution);
            };
            let stopped = app
                .send_as_roles(&collection_id, &roles, delay, on_result, &cancel)
                .await;
            app.collection_runs().remove(&id);
            let _ = app.inner.events.send(AppEvent::CollectionRunFinished {
                collection_run_id: id,
                stopped,
            });
        });
        Ok(CommandAck::CollectionRunStarted {
            collection_run_id: id,
            total: u32::try_from(total).unwrap_or(u32::MAX),
        })
    }

    fn report_comparison(
        &self,
        id: CollectionRunId,
        role: &Role,
        step: &Step,
        result: RunResult,
        execution: Execution,
    ) {
        let run_id = RunId(self.inner.next_run.fetch_add(1, Ordering::Relaxed));
        if let Ok(response) = &execution.response {
            self.keep_response(run_id, response.clone());
        }
        // Nobody listening is fine: then nobody wants it.
        let _ = self.inner.events.send(AppEvent::ComparisonProgress {
            collection_run_id: id,
            run_id,
            request_id: step.request.id.to_string(),
            environment_id: role.environment.to_string(),
            before: step.before,
            result,
            outcome: execution.into_view(),
        });
    }

    /// Sends the steps of one role after the other's; why it ended early.
    async fn send_as_roles(
        &self,
        collection_id: &str,
        roles: &[Role],
        delay: Duration,
        mut on_result: impl FnMut(&Role, &Step, RunResult, Execution) + Send,
        cancel: &AtomicBool,
    ) -> Option<RunStop> {
        let mut first = true;
        for role in roles {
            let mut context = SendContext {
                collection_id: collection_id.to_owned(),
                request_id: None,
                environment_id: Some(role.environment.to_string()),
                session: Some(self.inner.next_run.fetch_add(1, Ordering::Relaxed)),
            };
            let mut cancelled = false;
            for step in &role.steps {
                cancelled = !first && !pause(delay, cancel).await || cancel.load(Ordering::Relaxed);
                if cancelled {
                    break;
                }
                first = false;
                context.request_id = Some(step.request.id.to_string());
                let (result, execution) = self
                    .run_one(&step.path, &step.request, context.clone(), None, 1)
                    .await;
                on_result(role, step, result, execution);
            }
            let state = context.state_key();
            self.forget_runtime_variables(&state);
            self.forget_cookies(&state);
            if cancelled {
                return Some(RunStop::Cancelled);
            }
        }
        None
    }

    /// Sends every request something is expected of with its roles and
    /// compares the status.
    ///
    /// # Errors
    /// If the collection is not open, an environment does not exist, the
    /// expectations cannot be read or nothing is expected (of `plan.only`).
    pub async fn check_access(
        &self,
        collection_id: &str,
        plan: &AccessPlan,
    ) -> Result<AccessReport, AppError> {
        let opened = self.current(collection_id)?;
        let access = self.inner.store.expected_access(&opened.root)?;
        let roles = expected_roles(&opened, &access, plan)?;
        let mut results = Vec::new();
        let on_result = |role: &Role, step: &Step, result: RunResult, _: Execution| {
            results.push(AccessResult {
                environment: environment_tree::path(&opened.environments, role.environment),
                expected: if step.before {
                    None
                } else {
                    access.status(step.request.id, role.environment)
                },
                result,
            });
        };
        let cancel = AtomicBool::new(false);
        let stopped = self
            .send_as_roles(collection_id, &roles, plan.delay, on_result, &cancel)
            .await;
        Ok(AccessReport { results, stopped })
    }

    /// The expectations of a collection.
    pub(super) fn query_expected_access(
        &self,
        collection_id: &str,
    ) -> Result<QueryResult, AppError> {
        let opened = self.current(collection_id)?;
        let access = self.inner.store.expected_access(&opened.root)?;
        Ok(QueryResult::ExpectedAccess {
            access: view_of(&access),
        })
    }

    /// Records or forgets expected statuses; the others stay.
    pub(super) fn expect_access(
        &self,
        collection_id: &str,
        before_id: Option<&str>,
        statuses: &[ExpectedStatusView],
    ) -> Result<CommandAck, AppError> {
        let opened = self.current(collection_id)?;
        let mut access = self.inner.store.expected_access(&opened.root)?;
        access.before = before_id.map(item_id_from).transpose()?;
        for expected in statuses {
            let request = item_id_from(&expected.request_id)?;
            let environment = item_id_from(&expected.environment_id)?;
            let Some(status) = expected.status else {
                access.forget(request, environment);
                continue;
            };
            let path = path_of(&opened.collection.items, request).ok_or(AppError::UnknownItem)?;
            let name = environment_tree::path(&opened.environments, environment);
            if name.is_empty() {
                return Err(AppError::UnknownItem);
            }
            let status = ExpectedStatus {
                environment,
                name,
                status,
            };
            access.expect(request, &path.join("/"), status);
        }
        access.tidy();
        self.inner
            .store
            .write_expected_access(&opened.root, &access)?;
        Ok(CommandAck::AccessExpected {
            access: view_of(&access),
        })
    }
}

fn view_of(access: &ExpectedAccess) -> ExpectedAccessView {
    let statuses = access.requests.iter().flat_map(|request| {
        request.statuses.iter().map(|expected| ExpectedStatusView {
            request_id: request.id.to_string(),
            environment_id: expected.environment.to_string(),
            status: Some(expected.status),
        })
    });
    ExpectedAccessView {
        before_id: access.before.map(|id| id.to_string()),
        statuses: statuses.collect(),
    }
}

/// What to send to check `access`: per role the requests something is
/// expected of. Requests and environments that are gone are left out.
fn expected_roles(
    opened: &OpenedCollection,
    access: &ExpectedAccess,
    plan: &AccessPlan,
) -> Result<Vec<Role>, AppError> {
    let chosen = plan
        .environments
        .iter()
        .map(|name| environment_id(opened, Some(name)))
        .collect::<Result<Vec<_>, _>>()?;
    let run_plan = RunPlan {
        only: plan.only.clone(),
        ..RunPlan::default()
    };
    let candidates = steps(opened, &run_plan, false)?;
    let before = match steps_before(opened, access.before) {
        Err(AppError::UnknownItem) => return Err(AppError::AccessBeforeGone),
        steps => steps?,
    };
    let roles: Vec<Role> = opened
        .environments
        .iter()
        .filter(|environment| {
            chosen.is_empty() || chosen.contains(&Some(environment.id.to_string()))
        })
        .filter_map(|environment| {
            let expected: Vec<Step> = candidates
                .iter()
                .filter(|step| access.status(step.request.id, environment.id).is_some())
                .cloned()
                .collect();
            (!expected.is_empty()).then(|| Role {
                environment: environment.id,
                steps: after(&before, expected.into_iter()),
            })
        })
        .collect();
    if roles.is_empty() {
        return Err(AppError::NothingExpected);
    }
    Ok(roles)
}

#[cfg(test)]
#[path = "../tests/app_access.rs"]
mod tests;
