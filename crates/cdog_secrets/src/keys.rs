//! The user's keys (identities): the own key file in the app's config folder
//! (created on first use), imported SSH keys beside it, a key from the
//! [`CI_VARIABLE`] and unencrypted keys in `~/.ssh`. Private keys never
//! leave this crate.

use std::io::{ErrorKind, Write};
use std::path::Path;

use age::{Identity, IdentityFile, x25519};
use cdog_app::ports::{KeyOrigin, KeySource, SecretError, UserKey};

use crate::import::{self, Found};
use crate::ssh_keys::{self, SshKey};
use crate::{BoxedIdentity, KeyConfig, key_file, passphrase};

/// Environment variable with the content of an age key file (for CI).
pub const CI_VARIABLE: &str = "CDOG_IDENTITY";
/// Environment variable with another path for the own key file (other
/// location, isolated tests).
pub const IDENTITY_FILE_VARIABLE: &str = "CDOG_IDENTITY_FILE";

/// [`CI_VARIABLE`] before 0.6; pipelines may still set it.
pub(crate) const LEGACY_CI_VARIABLE: &str = "API_CLIENT_IDENTITY";
/// [`IDENTITY_FILE_VARIABLE`] before 0.6.
pub(crate) const LEGACY_IDENTITY_FILE_VARIABLE: &str = "API_CLIENT_IDENTITY_FILE";

/// More than any key file has; keeps a wrongly chosen file out of memory.
const MAX_KEY_FILE: u64 = 256 * 1024;

/// The own key from `file`; creates the file with a new key if missing.
pub(crate) fn own_identity(file: &Path) -> Result<x25519::Identity, SecretError> {
    match key_file::read(file)? {
        Some(text) => key_file::keys(&text)
            .next()
            .ok_or_else(|| key_error(file, "no age key in the file")),
        None => create(file),
    }
}

fn create(file: &Path) -> Result<x25519::Identity, SecretError> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|error| key_error(dir, error))?;
    }
    let identity = x25519::Identity::generate();
    let text = key_file::text_of(&identity);
    // `create_new`: never overwrite a key another instance just wrote.
    match key_file::private_options().create_new(true).open(file) {
        Ok(mut out) => {
            out.write_all(text.as_bytes())
                .and_then(|()| out.sync_all())
                .map_err(|error| key_error(file, error))?;
            Ok(identity)
        }
        Err(error) if error.kind() == ErrorKind::AlreadyExists => own_identity(file),
        Err(error) => Err(key_error(file, error)),
    }
}

/// Every key that may decrypt.
pub(crate) fn identities(config: &KeyConfig) -> Result<Vec<BoxedIdentity>, SecretError> {
    let mut identities = age_identities(config)?;
    for key in ssh_keys::imported(&config.identity_file) {
        let passphrase = match &key.key {
            age::ssh::Identity::Encrypted(_) => passphrase::load(config, &key.passphrase_file()),
            _ => None,
        };
        identities.extend(key.identity(passphrase.as_deref().map(String::as_str)));
    }
    if let Some(dir) = &config.ssh_dir {
        identities.extend(ssh_keys::in_ssh_folder(dir).filter_map(|key| key.identity(None)));
    }
    Ok(identities)
}

/// The age keys: own file (if it exists) and CI variable.
pub(crate) fn age_identities(config: &KeyConfig) -> Result<Vec<BoxedIdentity>, SecretError> {
    let mut identities = Vec::new();
    if let Some(text) = key_file::read(&config.identity_file)? {
        identities.extend(parse_file(text.as_bytes(), &config.identity_file)?);
    }
    if let Some(text) = &config.ci_identity {
        identities.extend(parse_file(text.as_bytes(), Path::new(CI_VARIABLE))?);
    }
    Ok(identities)
}

fn parse_file(data: &[u8], source: &Path) -> Result<Vec<BoxedIdentity>, SecretError> {
    let identities: Vec<Box<dyn Identity + Send + Sync>> = IdentityFile::from_buffer(data)
        .map_err(|error| key_error(source, error))?
        .into_identities()
        .map_err(|error| key_error(source, error))?;
    Ok(identities)
}

/// The user's keys as shown to them, each public key once. Creates none.
pub(crate) fn list(config: &KeyConfig) -> Result<Vec<UserKey>, SecretError> {
    let mut keys: Vec<UserKey> = Vec::new();
    let mut add = |public: String, origin: KeyOrigin| {
        if !keys.iter().any(|known| known.public == public) {
            keys.push(UserKey { public, origin });
        }
    };
    if let Some(text) = key_file::read(&config.identity_file)? {
        for (index, key) in key_file::keys(&text).enumerate() {
            let origin = if index == 0 {
                KeyOrigin::Own
            } else {
                KeyOrigin::ImportedAge
            };
            add(key.to_public().to_string(), origin);
        }
    }
    for key in ssh_keys::imported(&config.identity_file) {
        add(key.public, KeyOrigin::ImportedSsh);
    }
    if let Some(text) = &config.ci_identity {
        for key in key_file::keys(text) {
            add(key.to_public().to_string(), KeyOrigin::Variable);
        }
    }
    if let Some(dir) = &config.ssh_dir {
        for key in ssh_keys::in_ssh_folder(dir) {
            add(key.public, KeyOrigin::SshFolder);
        }
    }
    Ok(keys)
}

/// Adds a private key. The first age key becomes the user's own one.
pub(crate) fn import(
    config: &KeyConfig,
    source: KeySource<'_>,
    passphrase: Option<&str>,
) -> Result<(), SecretError> {
    let file;
    let data = match source {
        KeySource::Text(text) => text.as_bytes(),
        KeySource::File(path) => {
            file = read_key_file(path)?;
            &file
        }
    };
    let own_file = &config.identity_file;
    match import::read(data, passphrase)? {
        Found::Age(found) => {
            let mut text = key_file::read(own_file)?;
            for key in found {
                text = Some(match text {
                    None => key_file::text_of(&key),
                    Some(text) => key_file::with(&text, &key),
                });
            }
            key_file::write_private(own_file, text.unwrap_or_default().as_bytes())
        }
        Found::Ssh {
            text,
            public,
            encrypted,
        } => {
            let file = ssh_keys::file_for(own_file, &public);
            if let (true, Some(passphrase)) = (encrypted, passphrase) {
                let own = own_identity(own_file)?;
                let place = file.with_extension(ssh_keys::PASSPHRASE_EXTENSION);
                passphrase::save(&own, &place, passphrase)?;
            }
            key_file::write_private(&file, text.as_bytes())
        }
    }
}

fn read_key_file(path: &Path) -> Result<Vec<u8>, SecretError> {
    let size = std::fs::metadata(path)
        .map_err(|error| key_error(path, error))?
        .len();
    if size > MAX_KEY_FILE {
        return Err(SecretError::NotAPrivateKey);
    }
    std::fs::read(path).map_err(|error| key_error(path, error))
}

/// Makes an imported age key the user's own one; the former one stays.
pub(crate) fn use_as_own(config: &KeyConfig, public: &str) -> Result<(), SecretError> {
    let file = &config.identity_file;
    let text = key_file::read(file)?.unwrap_or_default();
    let changed = key_file::with_first(&text, public).ok_or(SecretError::NoSuchKey)?;
    key_file::write_private(file, changed.as_bytes())
}

/// Removes an imported key; never the own one.
pub(crate) fn remove(config: &KeyConfig, public: &str) -> Result<(), SecretError> {
    let file = &config.identity_file;
    let origin = list(config)?
        .into_iter()
        .find(|key| key.public == public)
        .map(|key| key.origin);
    match origin {
        Some(KeyOrigin::ImportedAge) => {
            keep_passphrases(config)?;
            let text = key_file::read(file)?.unwrap_or_default();
            key_file::write_private(file, key_file::without(&text, public).as_bytes())
        }
        Some(KeyOrigin::ImportedSsh) => ssh_keys::imported(file)
            .iter()
            .filter(|key| key.public == public)
            .try_for_each(delete),
        _ => Err(SecretError::NoSuchKey),
    }
}

/// Encrypts the stored passphrases for the current own key, before a former
/// one they may still need goes away.
fn keep_passphrases(config: &KeyConfig) -> Result<(), SecretError> {
    let own = own_identity(&config.identity_file)?;
    for key in ssh_keys::imported(&config.identity_file) {
        let place = key.passphrase_file();
        if let Some(text) = passphrase::load(config, &place) {
            passphrase::save(&own, &place, &text)?;
        }
    }
    Ok(())
}

fn delete(key: &SshKey) -> Result<(), SecretError> {
    let passphrase = key.passphrase_file();
    if passphrase.exists() {
        std::fs::remove_file(&passphrase).map_err(|error| key_error(&passphrase, error))?;
    }
    std::fs::remove_file(&key.file).map_err(|error| key_error(&key.file, error))
}

pub(crate) fn key_error(path: &Path, error: impl std::fmt::Display) -> SecretError {
    SecretError::Key(format!("{}: {error}", path.display()))
}
