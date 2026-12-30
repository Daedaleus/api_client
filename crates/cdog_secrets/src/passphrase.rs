//! Passphrases of imported SSH keys, encrypted for the user's own age key.

use std::path::Path;

use age::secrecy::zeroize::Zeroizing;
use age::x25519;
use cdog_app::ports::{SecretError, SecretValues};

use crate::{KeyConfig, key_file, keys, open, seal};

const NAME: &str = "passphrase";

pub(crate) fn save(own: &x25519::Identity, file: &Path, text: &str) -> Result<(), SecretError> {
    let values = SecretValues::from([(NAME.to_owned(), text.to_owned())]);
    let data = seal(&values, &[own.to_public().to_string()])?;
    key_file::write_private(file, &data)
}

/// The passphrase; `None` if there is none or no key opens it (the SSH key
/// is skipped then, like any other that cannot be used).
pub(crate) fn load(config: &KeyConfig, file: &Path) -> Option<Zeroizing<String>> {
    let data = std::fs::read(file).ok()?;
    let mut values = open(&data, &keys::age_identities(config).ok()?).ok()?;
    values.remove(NAME).map(Zeroizing::new)
}
