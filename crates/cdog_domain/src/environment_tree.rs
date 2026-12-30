//! Environments below other environments: a stage (`DEV`) with one
//! environment per role (`DEV/Customer`). The inner one has the variables of
//! the outer ones and overrides them.
//!
//! Files are edited by hand and merged by git, so a parent may be missing or
//! two environments may name each other: both end the chain, nothing fails.

use crate::collection::ItemId;
use crate::environment::Environment;

/// Between the names in the path of an environment.
const SEPARATOR: &str = "/";

/// The environment `id` with everything it belongs to, outermost (weakest)
/// first; empty if there is none.
#[must_use]
pub fn layers(environments: &[Environment], id: ItemId) -> Vec<&Environment> {
    let mut chain: Vec<&Environment> = Vec::new();
    let mut next = Some(id);
    while let Some(environment) =
        next.and_then(|id| environments.iter().find(|candidate| candidate.id == id))
    {
        if chain.iter().any(|known| known.id == environment.id) {
            break;
        }
        chain.push(environment);
        next = environment.parent;
    }
    chain.reverse();
    chain
}

/// The names from the outermost environment to `id`, e.g. `DEV/Customer`.
#[must_use]
pub fn path(environments: &[Environment], id: ItemId) -> String {
    let names: Vec<&str> = layers(environments, id)
        .iter()
        .map(|environment| environment.name.as_str())
        .collect();
    names.join(SEPARATOR)
}

/// Why no environment was found by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotFound {
    /// There is none.
    Unknown,
    /// Several have this name; their paths.
    Ambiguous(Vec<String>),
}

/// The environment with the path `wanted` (`DEV/Customer`), or with this
/// name if only one has it: picking one of several could mean the wrong
/// server.
///
/// # Errors
/// [`NotFound`] if none or several match.
pub fn find<'a>(
    environments: &'a [Environment],
    wanted: &str,
) -> Result<&'a Environment, NotFound> {
    let path_of = |environment: &Environment| path(environments, environment.id);
    let wanted = normalized(wanted);
    if let Some(found) = environments
        .iter()
        .find(|environment| normalized(&path_of(environment)) == wanted)
    {
        return Ok(found);
    }
    let named: Vec<&Environment> = environments
        .iter()
        .filter(|environment| normalized(&environment.name) == wanted)
        .collect();
    match named.as_slice() {
        [] => Err(NotFound::Unknown),
        [only] => Ok(only),
        several => Err(NotFound::Ambiguous(
            several.iter().map(|found| path_of(found)).collect(),
        )),
    }
}

/// Spaces around the separators do not matter.
fn normalized(path: &str) -> String {
    let names: Vec<&str> = path.split(SEPARATOR).map(str::trim).collect();
    names.join(SEPARATOR)
}

/// Whether `child` can belong to `parent`: it exists and does not belong to
/// `child` itself.
#[must_use]
pub fn can_belong_to(environments: &[Environment], child: ItemId, parent: ItemId) -> bool {
    let chain = layers(environments, parent);
    !chain.is_empty() && chain.iter().all(|environment| environment.id != child)
}

/// The environment `id` as one without parents: its path as the name and
/// every enabled variable that applies.
#[must_use]
pub fn flattened(environments: &[Environment], id: ItemId) -> Option<Environment> {
    let chain = layers(environments, id);
    let mut flat = Environment {
        name: path(environments, id),
        parent: None,
        variables: Vec::new(),
        ..(*chain.last()?).clone()
    };
    let enabled = chain
        .iter()
        .flat_map(|environment| &environment.variables)
        .filter(|variable| variable.enabled);
    for variable in enabled {
        let name = variable.name.trim();
        flat.variables.retain(|known| known.name.trim() != name);
        flat.variables.push(variable.clone());
    }
    Some(flat)
}

#[cfg(test)]
#[path = "tests/environment_tree.rs"]
mod tests;
