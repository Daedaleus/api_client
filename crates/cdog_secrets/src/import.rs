//! Private keys as people have them – an age key file (also protected with a
//! passphrase) or an SSH key – read for adding them to the user's keys.

use std::io::Read;

use age::armor::ArmoredReader;
use age::secrecy::SecretString;
use age::secrecy::zeroize::Zeroizing;
use age::{DecryptError, Decryptor, Encryptor, ssh, x25519};
use cdog_app::ports::SecretError;

use crate::ssh_keys::{self, Passphrase};

pub(crate) const SECRET_KEY_PREFIX: &str = "AGE-SECRET-KEY-";
const ARMOR: &str = "-----BEGIN AGE ENCRYPTED FILE-----";
const BINARY: &[u8] = b"age-encryption.org/";
const PEM: &str = "PRIVATE KEY-----";
const PUBLIC: [&str; 2] = ["age1", "ssh-"];

/// What was found in the text or file.
pub(crate) enum Found {
    /// The keys of an age key file.
    Age(Vec<x25519::Identity>),
    /// An SSH key.
    Ssh {
        /// The key as text (PEM), still encrypted if it was.
        text: Zeroizing<String>,
        /// Its public key.
        public: String,
        /// Whether it is encrypted; the passphrase was checked then.
        encrypted: bool,
    },
}

/// Reads a private key.
///
/// # Errors
/// If it is none, of an unsupported kind, or if the passphrase is missing or
/// wrong.
pub(crate) fn read(data: &[u8], passphrase: Option<&str>) -> Result<Found, SecretError> {
    let is_text = std::str::from_utf8(data).is_ok_and(|text| text.trim_start().starts_with(ARMOR));
    if is_text || data.starts_with(BINARY) {
        return key_file(&unlock(data, passphrase)?);
    }
    let text = std::str::from_utf8(data).map_err(|_| SecretError::NotAPrivateKey)?;
    // Pasted text may be indented or have other line ends.
    let mut lines = Zeroizing::new(String::with_capacity(text.len() + 1));
    for line in text.trim_start_matches('\u{feff}').lines() {
        lines.push_str(line.trim());
        lines.push('\n');
    }
    let text = lines;
    if text.contains(PEM) {
        return ssh_key(&text, passphrase);
    }
    if PUBLIC.iter().any(|prefix| text.trim().starts_with(prefix)) {
        return Err(SecretError::PublicKeyOnly);
    }
    key_file(&text)
}

fn key_file(text: &str) -> Result<Found, SecretError> {
    let keys = text
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with(SECRET_KEY_PREFIX))
        .map(|line| line.parse().map_err(|_| SecretError::NotAPrivateKey))
        .collect::<Result<Vec<x25519::Identity>, _>>()?;
    if keys.is_empty() {
        return Err(SecretError::NotAPrivateKey);
    }
    Ok(Found::Age(keys))
}

/// Opens a key file protected with `age --passphrase`.
fn unlock(data: &[u8], passphrase: Option<&str>) -> Result<Zeroizing<String>, SecretError> {
    let decryptor = Decryptor::new_buffered(ArmoredReader::new(data.trim_ascii_start()))
        .map_err(|_| SecretError::NotAPrivateKey)?;
    if !decryptor.is_scrypt() {
        return Err(SecretError::NotAPrivateKey);
    }
    let passphrase = passphrase.ok_or(SecretError::PassphraseNeeded)?;
    let identity = age::scrypt::Identity::new(SecretString::from(passphrase.to_owned()));
    let mut reader = decryptor
        .decrypt(std::iter::once(&identity as &dyn age::Identity))
        .map_err(unlock_error)?;
    let mut text = Zeroizing::new(String::new());
    reader
        .read_to_string(&mut text)
        .map_err(|_| SecretError::NotAPrivateKey)?;
    Ok(text)
}

fn ssh_key(text: &str, passphrase: Option<&str>) -> Result<Found, SecretError> {
    let start = text.find("-----BEGIN").unwrap_or_default();
    let text = Zeroizing::new(text[start..].to_owned());
    let key = ssh_keys::parse(text.as_bytes()).ok_or(SecretError::NotAPrivateKey)?;
    let encrypted = match &key {
        ssh::Identity::Unencrypted(_) => false,
        ssh::Identity::Encrypted(_) => true,
        ssh::Identity::Unsupported(kind) => {
            return Err(SecretError::UnsupportedKey(unsupported(kind)));
        }
    };
    let recipient = ssh::Recipient::try_from(key.clone())
        .map_err(|error| SecretError::UnsupportedKey(format!("{error:?}")))?;
    if encrypted {
        let passphrase = passphrase.ok_or(SecretError::PassphraseNeeded)?;
        check(&recipient, &key.with_callbacks(Passphrase::new(passphrase)))?;
    }
    Ok(Found::Ssh {
        text,
        public: recipient.to_string(),
        encrypted,
    })
}

/// Encrypts something and decrypts it with the key, to see that it works.
fn check(recipient: &ssh::Recipient, key: &impl age::Identity) -> Result<(), SecretError> {
    let damaged = |error: &dyn std::fmt::Display| SecretError::UnsupportedKey(error.to_string());
    let mut sealed = Vec::new();
    Encryptor::with_recipients(std::iter::once(recipient as &dyn age::Recipient))
        .map_err(|error| damaged(&error))?
        .wrap_output(&mut sealed)
        .and_then(age::stream::StreamWriter::finish)
        .map_err(|error| damaged(&error))?;
    Decryptor::new_buffered(sealed.as_slice())
        .and_then(|decryptor| {
            decryptor
                .decrypt(std::iter::once(key as &dyn age::Identity))
                .map(drop)
        })
        .map_err(unlock_error)
}

fn unlock_error(error: DecryptError) -> SecretError {
    match error {
        DecryptError::DecryptionFailed
        | DecryptError::KeyDecryptionFailed
        | DecryptError::NoMatchingKeys => SecretError::WrongPassphrase,
        other => SecretError::UnsupportedKey(other.to_string()),
    }
}

fn unsupported(kind: &ssh::UnsupportedKey) -> String {
    match kind {
        ssh::UnsupportedKey::EncryptedPem => "Proc-Type: 4,ENCRYPTED".to_owned(),
        ssh::UnsupportedKey::EncryptedSsh(kind)
        | ssh::UnsupportedKey::Hardware(kind)
        | ssh::UnsupportedKey::Type(kind) => kind.clone(),
    }
}
