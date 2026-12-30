//! Events for subscribers of [`crate::App`].
//!
//! JSON shape: `{"type": "runFinished", "runId": 1, "outcome": {…}}`.

use serde::Serialize;

use crate::command::{CollectionRunId, RunId, SocketId};
use crate::text::UserText;
use crate::view::{FlowResult, RunOutcomeView, RunResult, RunStop, SocketMessageView};

/// Something happened that a UI may want to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AppEvent {
    /// A request run ended, with a response or an error.
    RunFinished {
        /// The run from [`crate::CommandAck::RunStarted`].
        run_id: RunId,
        /// What happened.
        outcome: RunOutcomeView,
    },
    /// A request of a collection run is done.
    CollectionRunProgress {
        /// The run from [`crate::CommandAck::CollectionRunStarted`].
        collection_run_id: CollectionRunId,
        /// This request's sending, e.g. to save its response body.
        run_id: RunId,
        /// The saved request that was sent.
        request_id: String,
        /// The result as the run counts it.
        result: RunResult,
        /// The response as a tab shows it.
        outcome: RunOutcomeView,
    },
    /// A request of a comparison of roles is done.
    ComparisonProgress {
        /// The run from [`crate::CommandAck::CollectionRunStarted`].
        collection_run_id: CollectionRunId,
        /// This request's sending, e.g. to save its response body.
        run_id: RunId,
        /// The saved request that was sent.
        request_id: String,
        /// The environment it was sent with.
        environment_id: String,
        /// It was sent first, e.g. a login.
        before: bool,
        /// The result.
        result: RunResult,
        /// The response as a tab shows it.
        outcome: RunOutcomeView,
    },
    /// A value was tried; the result's iteration is its number, from 1.
    ValueTried {
        /// The run from [`crate::CommandAck::CollectionRunStarted`].
        collection_run_id: CollectionRunId,
        /// This request's sending, e.g. to save its response body.
        run_id: RunId,
        /// The result.
        result: RunResult,
        /// The response as a tab shows it, long bodies cut off.
        outcome: RunOutcomeView,
    },
    /// A flow of a run sent a request.
    FlowRequestSent {
        /// The run from [`crate::CommandAck::CollectionRunStarted`].
        collection_run_id: CollectionRunId,
        /// This request's sending, named in the flow's timeline.
        run_id: RunId,
        /// The saved request that was sent.
        request_id: String,
        /// The response as a tab shows it.
        outcome: RunOutcomeView,
    },
    /// A flow of a run is done.
    FlowFinished {
        /// The run from [`crate::CommandAck::CollectionRunStarted`].
        collection_run_id: CollectionRunId,
        /// Its tests.
        result: FlowResult,
    },
    /// A run of a collection or of flows ended.
    CollectionRunFinished {
        /// The run from [`crate::CommandAck::CollectionRunStarted`].
        collection_run_id: CollectionRunId,
        /// Why it ended early, if it did.
        stopped: Option<RunStop>,
    },
    /// A WebSocket connection is open.
    SocketOpened {
        /// The connection from [`crate::CommandAck::SocketOpening`].
        socket_id: SocketId,
    },
    /// The server sent a message.
    SocketMessage {
        /// The connection.
        socket_id: SocketId,
        /// The message.
        message: SocketMessageView,
    },
    /// A WebSocket connection ended or could not be opened.
    SocketClosed {
        /// The connection.
        socket_id: SocketId,
        /// The close code, if one was given.
        code: Option<u16>,
        /// The reason given; may be empty.
        reason: String,
        /// Why it broke or could not be opened; `null` if closed in order.
        error: Option<UserText>,
    },
    /// The request history changed (an entry was added or it was
    /// cleared).
    HistoryChanged {
        /// Why the newest request could not be recorded, if so.
        error: Option<UserText>,
    },
    /// Cookies could not be read from or written to disk; requests still
    /// use the ones in memory.
    CookiesNotKept {
        /// Why.
        error: UserText,
    },
}
