//! How a run of a collection or folder started in the app should go.

use serde::Deserialize;

/// The settings of a run from the runner dialog.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CollectionRunSettings {
    /// The folder or request to run; the whole collection if `None`.
    #[serde(default)]
    pub item_id: Option<String>,
    /// The chosen environment, if any.
    #[serde(default)]
    pub environment_id: Option<String>,
    /// How often to run; `None`: once per data row, at least once.
    #[serde(default)]
    pub iterations: Option<u32>,
    /// Only this iteration (from 1), with its data row: repeats part of a run.
    #[serde(default)]
    pub only_iteration: Option<u32>,
    /// A CSV or JSON file with one row of variables per iteration.
    #[serde(default)]
    pub data_file: Option<String>,
    /// Pause between two requests, in milliseconds.
    #[serde(default)]
    pub delay_ms: u32,
    /// Stop after the first request that did not pass.
    #[serde(default)]
    pub stop_on_failure: bool,
    /// A status of 400 or more does not count as failed.
    #[serde(default)]
    pub allow_error_status: bool,
    /// Responses must keep to the description the collection was imported
    /// from.
    #[serde(default)]
    pub check_schema: bool,
}
