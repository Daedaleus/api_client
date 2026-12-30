//! Encrypting secret variable values (ADR S4, `docs/adr/s4-age-keys.md`).
//! Implemented by `cdog_secrets` (age); the app never sees keys, only the
//! user's public key and encrypted bytes.

use std::collections::BTreeMap;
use std::path::Path;

use crate::text::{UserText, keys};

/// Secret values by name: the variables of an environment, or the entries of
/// a collection (see `app::item_secrets`).
pub type SecretValues = BTreeMap<String, String>;

/// Whose secret values are meant; each of them has its own encrypted file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretsOf<'a> {
    /// The environment in this file.
    Environment(&'a Path),
    /// The collection in this folder: the secrets of the collection itself,
    /// its folders and requests, and the login of its import source.
    Collection(&'a Path),
}

/// Where one of the user's keys comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum KeyOrigin {
    /// The user's own age key: new secrets are encrypted for it.
    Own,
    /// Another age key the user added.
    ImportedAge,
    /// An SSH key the user added.
    ImportedSsh,
    /// An unencrypted key in `~/.ssh`, used without being added.
    SshFolder,
    /// From an environment variable (CI).
    Variable,
}

/// One of the user's keys, by its public key.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct UserKey {
    /// The public key, to pass on to the team.
    pub public: String,
    /// Where it comes from.
    pub origin: KeyOrigin,
}

/// Where a private key is read from.
#[derive(Clone, Copy)]
pub enum KeySource<'a> {
    /// A file the user chose.
    File(&'a Path),
    /// Text the user pasted.
    Text(&'a str),
}

/// Encrypts and decrypts secret values.
pub trait SecretVault: Send + Sync + 'static {
    /// The user's own public key; creates the key on first use.
    ///
    /// # Errors
    /// If the key cannot be read or created.
    fn own_recipient(&self) -> Result<String, SecretError>;

    /// Checks that `recipient` is a public key this vault can encrypt for.
    ///
    /// # Errors
    /// [`SecretError::InvalidRecipient`] if it is not.
    fn check_recipient(&self, recipient: &str) -> Result<(), SecretError>;

    /// Encrypts `values` for every one of `recipients` (public keys as
    /// written in `.age-recipients`).
    ///
    /// # Errors
    /// If there is no recipient or one is not a valid public key.
    fn encrypt(&self, values: &SecretValues, recipients: &[String])
    -> Result<Vec<u8>, SecretError>;

    /// Decrypts what [`SecretVault::encrypt`] produced with one of the user's
    /// keys.
    ///
    /// # Errors
    /// If none of the user's keys fits or the data is damaged.
    fn decrypt(&self, data: &[u8]) -> Result<SecretValues, SecretError>;

    /// The user's keys, the own one first. Creates none.
    ///
    /// # Errors
    /// If the key file cannot be read.
    fn keys(&self) -> Result<Vec<UserKey>, SecretError>;

    /// Adds a private key (age or SSH) to the user's keys. The first age key
    /// becomes the own one. A key that is there already is no error.
    ///
    /// # Errors
    /// [`SecretError::PassphraseNeeded`] or [`SecretError::WrongPassphrase`]
    /// for a protected key; others if it is no private key or cannot be used
    /// or stored.
    fn import_key(
        &self,
        source: KeySource<'_>,
        passphrase: Option<&str>,
    ) -> Result<(), SecretError>;

    /// Makes an added age key the own one; the former one stays.
    ///
    /// # Errors
    /// [`SecretError::NoSuchKey`] if it is not an added age key.
    fn use_as_own_key(&self, public: &str) -> Result<(), SecretError>;

    /// Removes an added key.
    ///
    /// # Errors
    /// [`SecretError::NoSuchKey`] if it was not added by the user.
    fn remove_key(&self, public: &str) -> Result<(), SecretError>;
}

/// Why secrets cannot be encrypted or decrypted.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SecretError {
    /// None of the user's keys can decrypt the file.
    #[error("no key of this user can decrypt the secrets")]
    NoKey,
    /// No recipient to encrypt for.
    #[error("no recipients")]
    NoRecipients,
    /// A line of `.age-recipients` is not a public key.
    #[error("invalid recipient {0:?}")]
    InvalidRecipient(String),
    /// The encrypted file is damaged.
    #[error("damaged secrets: {0}")]
    Damaged(String),
    /// The user's own key cannot be read or created.
    #[error("key file: {0}")]
    Key(String),
    /// What the user wants to add is no private key.
    #[error("not an age or SSH private key")]
    NotAPrivateKey,
    /// It is only the public half.
    #[error("a public key, not a private one")]
    PublicKeyOnly,
    /// A private key of a kind that cannot decrypt secrets.
    #[error("unsupported key: {0}")]
    UnsupportedKey(String),
    /// The key is protected with a passphrase.
    #[error("the key needs a passphrase")]
    PassphraseNeeded,
    /// The passphrase does not fit.
    #[error("wrong passphrase")]
    WrongPassphrase,
    /// None of the keys the user added.
    #[error("no such key")]
    NoSuchKey,
}

impl SecretError {
    /// The text to show the user.
    #[must_use]
    pub fn user_text(&self) -> UserText {
        match self {
            Self::NoKey => UserText::new(keys::SECRET_NO_KEY),
            Self::NoRecipients => UserText::new(keys::SECRET_NO_RECIPIENTS),
            Self::InvalidRecipient(recipient) => {
                UserText::new(keys::SECRET_INVALID_RECIPIENT).with("recipient", recipient.clone())
            }
            Self::Damaged(detail) => {
                UserText::new(keys::SECRET_DAMAGED).with("detail", detail.clone())
            }
            Self::Key(detail) => UserText::new(keys::SECRET_KEY).with("detail", detail.clone()),
            Self::NotAPrivateKey => UserText::new(keys::KEY_NOT_PRIVATE),
            Self::PublicKeyOnly => UserText::new(keys::KEY_PUBLIC_ONLY),
            Self::UnsupportedKey(detail) => {
                UserText::new(keys::KEY_UNSUPPORTED).with("detail", detail.clone())
            }
            Self::PassphraseNeeded => UserText::new(keys::KEY_PASSPHRASE_NEEDED),
            Self::WrongPassphrase => UserText::new(keys::KEY_PASSPHRASE_WRONG),
            Self::NoSuchKey => UserText::new(keys::KEY_UNKNOWN),
        }
    }
}

impl<T: SecretVault> SecretVault for std::sync::Arc<T> {
    fn own_recipient(&self) -> Result<String, SecretError> {
        T::own_recipient(self)
    }
    fn check_recipient(&self, recipient: &str) -> Result<(), SecretError> {
        T::check_recipient(self, recipient)
    }
    fn encrypt(
        &self,
        values: &SecretValues,
        recipients: &[String],
    ) -> Result<Vec<u8>, SecretError> {
        T::encrypt(self, values, recipients)
    }
    fn decrypt(&self, data: &[u8]) -> Result<SecretValues, SecretError> {
        T::decrypt(self, data)
    }
    fn keys(&self) -> Result<Vec<UserKey>, SecretError> {
        T::keys(self)
    }
    fn import_key(
        &self,
        source: KeySource<'_>,
        passphrase: Option<&str>,
    ) -> Result<(), SecretError> {
        T::import_key(self, source, passphrase)
    }
    fn use_as_own_key(&self, public: &str) -> Result<(), SecretError> {
        T::use_as_own_key(self, public)
    }
    fn remove_key(&self, public: &str) -> Result<(), SecretError> {
        T::remove_key(self, public)
    }
}
