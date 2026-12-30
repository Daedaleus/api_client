//! Trying values: a saved request sent once per value, one after another
//! with a pause, every result reported as [`AppEvent::ValueTried`].
//!
//! The requests are not added to the history: hundreds of nearly the same
//! would push out everything else.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::App;
use super::collections::item_id_from;
use super::runner::{RunPlan, outcome_of, outgoing_of, pause, selected};
use super::script_runs::Execution;
use crate::command::{CollectionRunId, CommandAck, QueryResult, RunId};
use crate::error::AppError;
use crate::event::AppEvent;
use crate::ports::{BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretVault};
use crate::ports::{HistoryStore, ScriptAssist, SettingsStore};
use crate::try_places;
use crate::view::{
    MAX_TRIED_VALUES, OutgoingRequest, RunOutcomeView, RunResult, RunStop, SendContext,
    TestResultView, TrySettings,
};

/// How much of each body the table keeps, in bytes: there may be a thousand.
const KEPT_BODY: usize = 64 * 1024;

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
    /// The places of a saved request that can take a value.
    pub(super) fn query_try_places(
        &self,
        collection_id: &str,
        request_id: &str,
    ) -> Result<QueryResult, AppError> {
        let (_, request) = self.saved(collection_id, request_id, None)?;
        Ok(QueryResult::TryPlaces {
            places: try_places::places(&request),
        })
    }

    /// Starts trying values in the background.
    pub(super) fn start_tries(
        &self,
        collection_id: &str,
        settings: &TrySettings,
    ) -> Result<CommandAck, AppError> {
        if settings.values.is_empty() || settings.values.len() > MAX_TRIED_VALUES {
            return Err(AppError::ValuesToTry);
        }
        let (path, request) = self.saved(
            collection_id,
            &settings.request_id,
            settings.environment_id.clone(),
        )?;
        let requests = settings
            .values
            .iter()
            .map(|value| {
                let mut request = request.clone();
                try_places::put(&mut request, &settings.place, value)?;
                Ok(request)
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        let total = u32::try_from(requests.len()).unwrap_or(u32::MAX);
        let delay = Duration::from_millis(settings.delay_ms.into());
        let id = CollectionRunId(self.inner.next_run.fetch_add(1, Ordering::Relaxed));
        let cancel = Arc::new(AtomicBool::new(false));
        self.collection_runs().insert(id, Arc::clone(&cancel));
        let app = self.clone();
        self.inner.runtime.spawn(async move {
            let mut stopped = None;
            for (number, request) in (1..).zip(&requests) {
                if number > 1 && !pause(delay, &cancel).await || cancel.load(Ordering::Relaxed) {
                    stopped = Some(RunStop::Cancelled);
                    break;
                }
                let execution = app.run_unrecorded(request).await;
                app.report_try(id, number, &path, request, execution);
            }
            app.collection_runs().remove(&id);
            let _ = app.inner.events.send(AppEvent::CollectionRunFinished {
                collection_run_id: id,
                stopped,
            });
        });
        Ok(CommandAck::CollectionRunStarted {
            collection_run_id: id,
            total,
        })
    }

    fn report_try(
        &self,
        id: CollectionRunId,
        number: u32,
        path: &[String],
        request: &OutgoingRequest,
        execution: Execution,
    ) {
        let run_id = RunId(self.inner.next_run.fetch_add(1, Ordering::Relaxed));
        if let Ok(response) = &execution.response {
            self.keep_response(run_id, response.clone());
        }
        let tests = execution.tests.iter().map(TestResultView::from_result);
        let result = RunResult {
            iteration: number,
            path: path.to_vec(),
            method: request.method.clone(),
            outcome: outcome_of(&execution),
            tests: tests.collect(),
        };
        let mut outcome = execution.into_view();
        if let RunOutcomeView::Completed(response) = &mut outcome {
            let text = &mut response.body.text;
            if text.len() > KEPT_BODY {
                text.truncate(text.floor_char_boundary(KEPT_BODY));
                response.body.truncated = true;
            }
        }
        // Nobody listening is fine: then nobody wants it.
        let _ = self.inner.events.send(AppEvent::ValueTried {
            collection_run_id: id,
            run_id,
            result,
            outcome,
        });
    }

    /// A saved request as it would be sent, with its path of names.
    fn saved(
        &self,
        collection_id: &str,
        request_id: &str,
        environment_id: Option<String>,
    ) -> Result<(Vec<String>, OutgoingRequest), AppError> {
        let opened = self.current(collection_id)?;
        let plan = RunPlan {
            only_item: Some(item_id_from(request_id)?),
            ..RunPlan::default()
        };
        let mut found = selected(&opened.collection.items, &plan)?.into_iter();
        let (path, request) = found.next().ok_or(AppError::UnknownItem)?;
        if request.id.to_string() != request_id {
            // A folder.
            return Err(AppError::UnknownItem);
        }
        let context = SendContext {
            collection_id: collection_id.to_owned(),
            request_id: Some(request_id.to_owned()),
            environment_id,
            session: None,
        };
        Ok((path, outgoing_of(request, context)))
    }
}

#[cfg(test)]
#[path = "../tests/app_tries.rs"]
mod tests;
