//! Keeping the cookie jars between two starts – in the app's data folder,
//! never in a collection.

use std::sync::Arc;

use crate::text::{UserText, keys};

/// Stores the contents of cookie jars by name. Cookies are credentials, so
/// the app hands over encrypted bytes only (see `app::cookies`).
///
/// The app holds this port as a trait object, not as one more type
/// parameter: it is called rarely and has no async methods.
pub trait CookieStore: Send + Sync + 'static {
    /// What was last saved as `jar`; `None` if nothing was.
    ///
    /// # Errors
    /// If it cannot be read.
    fn load(&self, jar: &str) -> Result<Option<Vec<u8>>, CookieStoreError>;

    /// Keeps `data` as `jar`, replacing what was there.
    ///
    /// # Errors
    /// If it cannot be written.
    fn save(&self, jar: &str, data: &[u8]) -> Result<(), CookieStoreError>;

    /// Removes `jar`; nothing to remove is fine.
    ///
    /// # Errors
    /// If it cannot be removed.
    fn remove(&self, jar: &str) -> Result<(), CookieStoreError>;

    /// Moves a `jar` that cannot be used out of the way, so the next save
    /// does not overwrite it.
    ///
    /// # Errors
    /// If it cannot be moved.
    fn set_aside(&self, jar: &str) -> Result<(), CookieStoreError>;
}

impl<T: CookieStore> CookieStore for Arc<T> {
    fn load(&self, jar: &str) -> Result<Option<Vec<u8>>, CookieStoreError> {
        T::load(self, jar)
    }

    fn save(&self, jar: &str, data: &[u8]) -> Result<(), CookieStoreError> {
        T::save(self, jar, data)
    }

    fn remove(&self, jar: &str) -> Result<(), CookieStoreError> {
        T::remove(self, jar)
    }

    fn set_aside(&self, jar: &str) -> Result<(), CookieStoreError> {
        T::set_aside(self, jar)
    }
}

/// Why cookies could not be read or kept.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct CookieStoreError(pub String);

impl CookieStoreError {
    /// The text to show the user.
    #[must_use]
    pub fn user_text(&self) -> UserText {
        UserText::new(keys::COOKIES).with("detail", self.0.clone())
    }
}

/// Keeps nothing (for programs whose cookies end with them, like the
/// command line runner).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoCookieStore;

impl CookieStore for NoCookieStore {
    fn load(&self, _jar: &str) -> Result<Option<Vec<u8>>, CookieStoreError> {
        Ok(None)
    }

    fn save(&self, _jar: &str, _data: &[u8]) -> Result<(), CookieStoreError> {
        Ok(())
    }

    fn remove(&self, _jar: &str) -> Result<(), CookieStoreError> {
        Ok(())
    }

    fn set_aside(&self, _jar: &str) -> Result<(), CookieStoreError> {
        Ok(())
    }
}
