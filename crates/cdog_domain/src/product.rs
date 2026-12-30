//! What the program is called in files and folders, and what it was called
//! before 0.6: collections, keys and settings from then still work.

/// Identifies the desktop app to the operating system; its folders for
/// settings and data are called like this (as in `tauri.conf.json`).
pub const APP_ID: &str = "io.github.daedaleus.cdog";
/// [`APP_ID`] before 0.6.
pub const LEGACY_APP_ID: &str = "io.github.daedaleus.apiclient";

/// Begins the `format` of every file.
const FORMAT_PREFIX: &str = "cdog/";
/// [`FORMAT_PREFIX`] before 0.6.
const LEGACY_FORMAT_PREFIX: &str = "api-client/";

/// Whether a file with the format name `found` is one of the format
/// `expected` (e.g. `cdog/request`), under its current or its former name.
#[must_use]
pub fn is_format(found: &str, expected: &str) -> bool {
    found == expected
        || found
            .strip_prefix(LEGACY_FORMAT_PREFIX)
            .is_some_and(|kind| expected.strip_prefix(FORMAT_PREFIX) == Some(kind))
}

#[cfg(test)]
#[path = "tests/product.rs"]
mod tests;
