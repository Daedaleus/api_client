//! [`FileCookies`]: the cookie jars as files in the app's data folder
//! (never in a collection): `cookies/<jar>.age`, one per collection. The
//! app encrypts the contents; this module only sees bytes.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use cdog_app::ports::{CookieStore, CookieStoreError};

use crate::document::write_atomically;

/// Folder name in the data folder.
pub const COOKIES_DIR: &str = "cookies";
const EXTENSION: &str = "age";

/// The cookie jars in `<folder>/cookies/`.
#[derive(Debug, Clone)]
pub struct FileCookies {
    folder: PathBuf,
}

impl FileCookies {
    /// The jars in `folder` (created when the first one is saved).
    #[must_use]
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.join(COOKIES_DIR),
        }
    }

    /// The file of `jar`. Names are collection ids or fixed words; anything
    /// else (a path) is refused.
    fn file(&self, jar: &str) -> Result<PathBuf, CookieStoreError> {
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
        if jar.is_empty() || !jar.chars().all(plain) {
            return Err(CookieStoreError(format!("invalid name {jar:?}")));
        }
        Ok(self.folder.join(format!("{jar}.{EXTENSION}")))
    }
}

impl CookieStore for FileCookies {
    fn load(&self, jar: &str) -> Result<Option<Vec<u8>>, CookieStoreError> {
        let path = self.file(jar)?;
        match std::fs::read(&path) {
            Ok(data) => Ok(Some(data)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(failed(&path, &error)),
        }
    }

    fn save(&self, jar: &str, data: &[u8]) -> Result<(), CookieStoreError> {
        let path = self.file(jar)?;
        std::fs::create_dir_all(&self.folder).map_err(|error| failed(&self.folder, &error))?;
        write_atomically(&path, data).map_err(|error| CookieStoreError(error.to_string()))
    }

    fn remove(&self, jar: &str) -> Result<(), CookieStoreError> {
        let path = self.file(jar)?;
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(failed(&path, &error)),
        }
    }

    fn set_aside(&self, jar: &str) -> Result<(), CookieStoreError> {
        let path = self.file(jar)?;
        let backup = path.with_extension(format!("{EXTENSION}.{}.bak", now_ms()));
        std::fs::rename(&path, backup).map_err(|error| failed(&path, &error))
    }
}

fn failed(path: &Path, error: &std::io::Error) -> CookieStoreError {
    CookieStoreError(format!("{}: {error}", path.display()))
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis())
}

#[cfg(test)]
#[path = "tests/cookies.rs"]
mod tests;
