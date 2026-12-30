//! What files are called that say what they are. From 0.6 on the names begin
//! with `cdog/` instead of `api-client/`; both are read, so a team need not
//! update everyone on the same day.

/// Begins the `format` of every file.
const FORMAT_PREFIX: &str = "api-client/";
/// [`FORMAT_PREFIX`] from 0.6 on.
const NEXT_FORMAT_PREFIX: &str = "cdog/";

/// Whether a file with the format name `found` is one of the format
/// `expected` (e.g. `api-client/request`), under either name.
#[must_use]
pub fn is_format(found: &str, expected: &str) -> bool {
    found == expected
        || found
            .strip_prefix(NEXT_FORMAT_PREFIX)
            .is_some_and(|kind| expected.strip_prefix(FORMAT_PREFIX) == Some(kind))
}

#[cfg(test)]
#[path = "tests/product.rs"]
mod tests;
