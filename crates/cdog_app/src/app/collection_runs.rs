//! Runs of a collection or folder started in the app: checked at once, then
//! sent in the background, every result reported as
//! [`AppEvent::CollectionRunProgress`] and the end as
//! [`AppEvent::CollectionRunFinished`]. A run can be cancelled; it then
//! stops after the request on its way.
//!
//! Each request of the run gets its own [`RunId`] and its response is kept
//! like a single send's, so the UI can show it, save its body or keep it as
//! an example.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::Duration;

use cdog_domain::environment_tree;

use super::App;
use super::collections::item_id_from;
use super::runner::RunPlan;
use crate::command::{CollectionRunId, CommandAck, RunId};
use crate::error::AppError;
use crate::event::AppEvent;
use crate::ports::{BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretVault};
use crate::ports::{HistoryStore, ScriptAssist, SettingsStore};
use crate::view::CollectionRunSettings;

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
    /// Starts a run of a collection or folder in the background.
    pub(super) fn start_collection_run(
        &self,
        collection_id: &str,
        settings: &CollectionRunSettings,
    ) -> Result<CommandAck, AppError> {
        let plan = self.plan_of(collection_id, settings)?;
        let prepared = self.prepare_run(collection_id, &plan)?;
        let total = u32::try_from(prepared.len())
            .unwrap_or(u32::MAX)
            .saturating_mul(u32::try_from(plan.iterations_to_run().len()).unwrap_or(u32::MAX));
        let id = CollectionRunId(self.inner.next_run.fetch_add(1, Ordering::Relaxed));
        let cancel = Arc::new(AtomicBool::new(false));
        self.collection_runs().insert(id, Arc::clone(&cancel));
        let app = self.clone();
        self.inner.runtime.spawn(async move {
            let report = app
                .run_prepared(
                    &prepared,
                    &plan,
                    |result, request, execution| {
                        let run_id = RunId(app.inner.next_run.fetch_add(1, Ordering::Relaxed));
                        if let Ok(response) = &execution.response {
                            app.keep_response(run_id, response.clone());
                        }
                        // Nobody listening is fine: then nobody wants it.
                        let _ = app.inner.events.send(AppEvent::CollectionRunProgress {
                            collection_run_id: id,
                            run_id,
                            request_id: request.id.to_string(),
                            result: result.clone(),
                            outcome: execution.into_view(),
                        });
                    },
                    &cancel,
                )
                .await;
            app.collection_runs().remove(&id);
            let _ = app.inner.events.send(AppEvent::CollectionRunFinished {
                collection_run_id: id,
                stopped: report.stopped,
            });
        });
        Ok(CommandAck::CollectionRunStarted {
            collection_run_id: id,
            total,
        })
    }

    /// Stops a run after the request on its way; a run that is over
    /// already is fine.
    pub(super) fn cancel_collection_run(&self, id: CollectionRunId) -> CommandAck {
        if let Some(cancel) = self.collection_runs().get(&id) {
            cancel.store(true, Ordering::Relaxed);
        }
        CommandAck::CollectionRunCancelled
    }

    /// The run plan for the dialog's settings: ids to names, the data file
    /// read.
    fn plan_of(
        &self,
        collection_id: &str,
        settings: &CollectionRunSettings,
    ) -> Result<RunPlan, AppError> {
        let opened = self.current(collection_id)?;
        let environment = match &settings.environment_id {
            None => None,
            Some(id) => {
                let path = environment_tree::path(&opened.environments, item_id_from(id)?);
                if path.is_empty() {
                    return Err(AppError::UnknownItem);
                }
                Some(path)
            }
        };
        let only_item = match &settings.item_id {
            // The collection itself is all of it.
            Some(id) if *id != opened.collection.id.to_string() => Some(item_id_from(id)?),
            _ => None,
        };
        let data = match &settings.data_file {
            Some(file) => self.read_data_file(Path::new(file))?,
            None => Vec::new(),
        };
        Ok(RunPlan {
            environment,
            only: None,
            only_item,
            iterations: settings.iterations,
            only_iteration: settings.only_iteration,
            data,
            delay: Duration::from_millis(settings.delay_ms.into()),
            stop_on_failure: settings.stop_on_failure,
            allow_error_status: settings.allow_error_status,
            check_schema: settings.check_schema,
        })
    }

    pub(super) fn collection_runs(
        &self,
    ) -> MutexGuard<'_, HashMap<CollectionRunId, Arc<AtomicBool>>> {
        self.inner
            .collection_runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
#[path = "../tests/app_collection_runs.rs"]
mod tests;
