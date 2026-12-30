//! A login the user enters for a download.

use serde::Deserialize;

/// User name and password, stored only if the user wants that (encrypted).
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct LoginView {
    /// User name.
    pub username: String,
    /// Password.
    pub password: String,
    /// Remember it, encrypted in the collection, for the next update.
    #[serde(default)]
    pub remember: bool,
}

impl std::fmt::Debug for LoginView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginView")
            .field("username", &self.username)
            .field("password", &"***")
            .field("remember", &self.remember)
            .finish()
    }
}
