//! The app's own folders (settings, key, history, what the web view keeps).
//! They are called after the app, which had another name before 0.6: the
//! desktop app renames the old ones before it starts, the command line only
//! reads from wherever they are.

use std::path::{Path, PathBuf};

use cdog_domain::product::{APP_ID, LEGACY_APP_ID};

use crate::error::StorageError;

/// The folder that holds the settings folders of all programs.
#[must_use]
pub fn config_base() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        in_home("Library/Application Support")
    } else {
        from_variable("XDG_CONFIG_HOME").or_else(|| in_home(".config"))
    }
}

/// Every folder in which the desktop app has a folder of its own. What a
/// running app keeps open comes first: if that cannot be renamed, nothing is.
#[must_use]
pub fn bases() -> Vec<PathBuf> {
    let others = if cfg!(windows) {
        vec![std::env::var_os("LOCALAPPDATA").map(PathBuf::from)]
    } else if cfg!(target_os = "macos") {
        vec![in_home("Library/WebKit")]
    } else {
        vec![from_variable("XDG_DATA_HOME").or_else(|| in_home(".local/share"))]
    };
    others
        .into_iter()
        .chain([config_base()])
        .flatten()
        .collect()
}

/// The app's folder in `base`: the one with the former name as long as there
/// is no other, or only an empty one.
#[must_use]
pub fn in_use(base: &Path) -> PathBuf {
    let (current, legacy) = (base.join(APP_ID), base.join(LEGACY_APP_ID));
    if !is_used(&current) && legacy.exists() {
        legacy
    } else {
        current
    }
}

/// Gives the app's folders in `bases` their current name. A folder that has
/// it already is left alone, and so is the old one next to it.
///
/// # Errors
/// If a folder cannot be renamed, e.g. because the former version is still
/// running. Nothing is lost; the next call goes on.
pub fn adopt_legacy(bases: &[PathBuf]) -> Result<(), StorageError> {
    for base in bases {
        let old = in_use(base);
        let current = base.join(APP_ID);
        if old != current {
            // Empty, see `in_use`; anything else would make this fail.
            if current.exists() {
                std::fs::remove_dir(&current).map_err(|error| StorageError::io(&current, error))?;
            }
            std::fs::rename(&old, &current).map_err(|error| StorageError::io(&old, error))?;
        }
    }
    Ok(())
}

/// Whether there is something in `folder`; one that cannot be read counts.
fn is_used(folder: &Path) -> bool {
    match std::fs::read_dir(folder) {
        Ok(mut entries) => entries.next().is_some(),
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
}

fn in_home(folder: &str) -> Option<PathBuf> {
    std::env::home_dir().map(|home| home.join(folder))
}

/// A folder from the environment; relative ones do not count (XDG).
fn from_variable(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

#[cfg(test)]
#[path = "tests/app_folders.rs"]
mod tests;
