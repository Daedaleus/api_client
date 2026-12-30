//! Trying values: one request sent again and again, each time with another
//! value at the same place.

use serde::{Deserialize, Serialize};

/// How many values one run tries at most.
pub const MAX_TRIED_VALUES: usize = 1000;

/// A place in a request that takes a value. Rows are numbered from 0 as in
/// the editor, switched-off ones included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TryPlace {
    /// A variable, wherever the request uses it.
    Variable {
        /// Its name.
        name: String,
    },
    /// A path variable (`:name`).
    Path {
        /// Its name, without the colon.
        name: String,
    },
    /// A parameter in the URL's query.
    Query {
        /// Which one.
        index: usize,
    },
    /// The value of a header.
    Header {
        /// Which row.
        index: usize,
    },
    /// The value of a form field.
    Field {
        /// Which row.
        index: usize,
    },
    /// A value in the JSON body.
    Json {
        /// JSON pointer to it, e.g. `/items/0/id`.
        pointer: String,
    },
}

/// A place to choose from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TryPlaceView {
    /// The place.
    pub place: TryPlace,
    /// Its name for people: of the variable, header …, or the pointer.
    pub name: String,
    /// What is there now, as entered; empty for variables.
    pub current: String,
}

/// What to try, and how.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TrySettings {
    /// The saved request.
    pub request_id: String,
    /// The chosen environment, if any.
    #[serde(default)]
    pub environment_id: Option<String>,
    /// Where the values go.
    pub place: TryPlace,
    /// The values in order, at most [`MAX_TRIED_VALUES`].
    pub values: Vec<String>,
    /// Pause between two requests, in milliseconds.
    #[serde(default)]
    pub delay_ms: u32,
}
