//! Environments as the editor shows and returns them.

use cdog_domain::environment::{Environment, EnvironmentColor};
use serde::{Deserialize, Serialize};

use super::VariableDraft;
use super::collection::non_empty;
use crate::error::AppError;

/// The colour an environment is marked with (serialized in camelCase).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum EnvironmentColorView {
    /// Red.
    Red,
    /// Orange.
    Orange,
    /// Yellow.
    Yellow,
    /// Green.
    Green,
    /// Blue.
    Blue,
    /// Purple.
    Purple,
}

impl From<EnvironmentColor> for EnvironmentColorView {
    fn from(color: EnvironmentColor) -> Self {
        match color {
            EnvironmentColor::Red => Self::Red,
            EnvironmentColor::Orange => Self::Orange,
            EnvironmentColor::Yellow => Self::Yellow,
            EnvironmentColor::Green => Self::Green,
            EnvironmentColor::Blue => Self::Blue,
            EnvironmentColor::Purple => Self::Purple,
        }
    }
}

impl From<EnvironmentColorView> for EnvironmentColor {
    fn from(color: EnvironmentColorView) -> Self {
        match color {
            EnvironmentColorView::Red => Self::Red,
            EnvironmentColorView::Orange => Self::Orange,
            EnvironmentColorView::Yellow => Self::Yellow,
            EnvironmentColorView::Green => Self::Green,
            EnvironmentColorView::Blue => Self::Blue,
            EnvironmentColorView::Purple => Self::Purple,
        }
    }
}

/// An environment with its variables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentDraft {
    /// Environment id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// The id of the environment it belongs to, whose variables it takes
    /// over; `null` for none.
    #[serde(default)]
    pub parent_id: Option<String>,
    /// Its colour; `null` for none.
    #[serde(default)]
    pub color: Option<EnvironmentColorView>,
    /// Variables in display order.
    pub variables: Vec<VariableDraft>,
    /// The file is never written (set by the app, ignored when saving).
    #[serde(default)]
    pub read_only: bool,
}

impl EnvironmentDraft {
    /// The editor's view of `environment`.
    #[must_use]
    pub fn from_environment(environment: &Environment, read_only: bool) -> Self {
        Self {
            id: environment.id.to_string(),
            name: environment.name.clone(),
            parent_id: environment.parent.map(|id| id.to_string()),
            color: environment.color.map(Into::into),
            variables: VariableDraft::list(&environment.variables),
            read_only,
        }
    }

    /// The environment the editor describes.
    ///
    /// # Errors
    /// If an id or the name is not valid.
    pub fn to_environment(&self) -> Result<Environment, AppError> {
        Ok(Environment {
            id: self.id.parse().map_err(|_| AppError::UnknownItem)?,
            name: non_empty(&self.name)?.to_owned(),
            parent: self
                .parent_id
                .as_deref()
                .map(|id| id.parse().map_err(|_| AppError::UnknownItem))
                .transpose()?,
            color: self.color.map(Into::into),
            variables: VariableDraft::to_variables(&self.variables),
        })
    }
}

#[cfg(test)]
#[path = "../tests/view_environment.rs"]
mod tests;
