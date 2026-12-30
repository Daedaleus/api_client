//! Environments and `{{variable}}` placeholders.
//!
//! An environment is a named set of variables (`Local`, `Staging` …). Before
//! a request is sent, every `{{name}}` in its URL, headers and body is
//! replaced by the value of the variable `name` in the chosen environment.
//! Values are inserted as they are – a `{{…}}` inside a value is not resolved
//! again, so variables cannot refer to each other in circles.

use std::collections::HashMap;
use std::hash::BuildHasher;

use crate::collection::ItemId;

/// A named set of variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    /// Identity.
    pub id: ItemId,
    /// Display name, e.g. `Staging`.
    pub name: String,
    /// The environment this one belongs to: its variables apply here too, own
    /// ones win (see [`crate::environment_tree`]).
    pub parent: Option<ItemId>,
    /// What it is marked with, so production is not used by mistake.
    pub color: Option<EnvironmentColor>,
    /// Variables in display order.
    pub variables: Vec<Variable>,
}

/// The colours an [`Environment`] can be marked with. Names instead of free
/// values: the UI picks shades that are readable in every theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvironmentColor {
    /// Red, e.g. for production.
    Red,
    /// Orange.
    Orange,
    /// Yellow, e.g. for integration.
    Yellow,
    /// Green, e.g. for development.
    Green,
    /// Blue.
    Blue,
    /// Purple.
    Purple,
}

impl EnvironmentColor {
    /// Every colour, in the order they are offered.
    pub const ALL: [Self; 6] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Purple,
    ];

    /// The name used in files.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Purple => "purple",
        }
    }

    /// The colour called `name` in a file.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|color| color.as_str() == name)
    }
}

/// One variable of an [`Environment`].
#[derive(Clone, PartialEq, Eq)]
pub struct Variable {
    /// Name used in `{{name}}`.
    pub name: String,
    /// Value inserted for it. For a secret: the decrypted value, empty while
    /// it is not known (it is never stored in plain text).
    pub value: String,
    /// Disabled variables are kept but not used.
    pub enabled: bool,
    /// The value is a secret: stored encrypted, never shown or logged.
    pub secret: bool,
}

/// Shown in place of a secret value.
const MASK: &str = "***";

impl std::fmt::Debug for Variable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let value = if self.secret { MASK } else { &self.value };
        f.debug_struct("Variable")
            .field("name", &self.name)
            .field("value", &value)
            .field("enabled", &self.enabled)
            .field("secret", &self.secret)
            .finish()
    }
}

impl Variable {
    /// An enabled, plain variable.
    #[must_use]
    pub fn plain(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            enabled: true,
            secret: false,
        }
    }
}

impl Environment {
    /// A new environment without variables.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: ItemId::new(),
            name: name.into(),
            parent: None,
            color: None,
            variables: Vec::new(),
        }
    }

    /// Whether any variable is a secret.
    #[must_use]
    pub fn has_secrets(&self) -> bool {
        self.variables.iter().any(|variable| variable.secret)
    }

    /// The values of the enabled variables by name. If a name occurs twice,
    /// the later row wins (as in an assignment list). Secrets whose value is
    /// not known (not decrypted) are left out.
    #[must_use]
    pub fn values(&self) -> HashMap<&str, &str> {
        let mut values = HashMap::new();
        add_values(&mut values, &self.variables);
        values
    }
}

/// Adds the usable variables of `variables` to `values`, replacing earlier
/// values of the same name: enabled ones whose value is known (a secret that
/// was not decrypted is left out). Within the list the later row wins.
pub fn add_values<'a, S: BuildHasher>(
    values: &mut HashMap<&'a str, &'a str, S>,
    variables: &'a [Variable],
) {
    for variable in variables {
        if variable.enabled && !(variable.secret && variable.value.is_empty()) {
            values.insert(variable.name.trim(), variable.value.as_str());
        }
    }
}

/// A `{{name}}` without a value.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("variable {0:?} is not defined")]
pub struct UnresolvedVariable(pub String);

const OPEN: &str = "{{";
const CLOSE: &str = "}}";

/// Replaces every `{{name}}` in `text` with `lookup(name)`. Spaces around the
/// name are ignored; an unclosed `{{` stays as it is.
///
/// # Errors
/// [`UnresolvedVariable`] for the first name `lookup` does not know.
pub fn interpolate<V: AsRef<str>>(
    text: &str,
    lookup: impl Fn(&str) -> Option<V>,
) -> Result<String, UnresolvedVariable> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(OPEN) {
        let after_open = &rest[start + OPEN.len()..];
        let Some(end) = after_open.find(CLOSE) else {
            break;
        };
        let name = after_open[..end].trim();
        out.push_str(&rest[..start]);
        let value = lookup(name).ok_or_else(|| UnresolvedVariable(name.to_owned()))?;
        out.push_str(value.as_ref());
        rest = &after_open[end + CLOSE.len()..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The names in the `{{name}}` placeholders of `text`, as [`interpolate`]
/// finds them; repeated names are repeated.
pub fn placeholder_names(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let after_open = &rest[rest.find(OPEN)? + OPEN.len()..];
        let end = after_open.find(CLOSE)?;
        rest = &after_open[end + CLOSE.len()..];
        Some(after_open[..end].trim())
    })
}

#[cfg(test)]
#[path = "tests/environment.rs"]
mod tests;
