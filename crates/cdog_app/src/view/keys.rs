//! Adding a private key to the user's own keys.

use serde::Deserialize;

/// A private key to add: a file, or pasted text.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(
    tag = "from",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum KeyInput {
    /// A file the user chose.
    File {
        /// Its path.
        path: String,
    },
    /// Pasted text.
    Text {
        /// The private key.
        text: String,
    },
}

/// A private key to add with its passphrase; never shown in logs.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct KeyDraft {
    /// The key.
    pub key: KeyInput,
    /// The passphrase of a protected key.
    pub passphrase: Option<String>,
}

impl std::fmt::Debug for KeyDraft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyDraft").finish_non_exhaustive()
    }
}
