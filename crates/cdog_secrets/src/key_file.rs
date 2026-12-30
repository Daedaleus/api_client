//! The own key file (`identity.txt`): an ordinary age key file. Its first key
//! is the user's own one, further ones only decrypt.

use std::io::{ErrorKind, Write};
use std::path::Path;

use age::secrecy::ExposeSecret;
use age::secrecy::zeroize::Zeroizing;
use age::x25519;
use cdog_app::ports::SecretError;

use crate::import::SECRET_KEY_PREFIX;
use crate::keys::key_error;

const HEADER: &str = "# CDog: your private key for secrets. Never share or commit it.\n";

/// The file's text; `None` if there is no file.
pub(crate) fn read(file: &Path) -> Result<Option<Zeroizing<String>>, SecretError> {
    match std::fs::read_to_string(file) {
        Ok(text) => Ok(Some(Zeroizing::new(text))),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(key_error(file, error)),
    }
}

/// The age keys in a key file's text, in order.
pub(crate) fn keys(text: &str) -> impl Iterator<Item = x25519::Identity> {
    text.lines().filter_map(key_in)
}

fn key_in(line: &str) -> Option<x25519::Identity> {
    let line = line.trim();
    line.starts_with(SECRET_KEY_PREFIX)
        .then(|| line.parse().ok())
        .flatten()
}

/// The text of a file with this one key.
pub(crate) fn text_of(key: &x25519::Identity) -> Zeroizing<String> {
    Zeroizing::new(format!("{HEADER}{}", *entry(key)))
}

fn entry(key: &x25519::Identity) -> Zeroizing<String> {
    Zeroizing::new(format!(
        "{}\n{}\n",
        comment(key),
        key.to_string().expose_secret()
    ))
}

fn comment(key: &x25519::Identity) -> String {
    format!("# public key: {}", key.to_public())
}

/// The text with `key` added at the end, unless it is there already.
pub(crate) fn with(text: &str, key: &x25519::Identity) -> Zeroizing<String> {
    let public = key.to_public().to_string();
    let end = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    if keys(text).any(|known| known.to_public().to_string() == public) {
        return Zeroizing::new(text.to_owned());
    }
    Zeroizing::new(format!("{text}{end}{}", *entry(key)))
}

/// The text without the key whose public key is `public`; everything else
/// stays as it is.
pub(crate) fn without(text: &str, public: &str) -> Zeroizing<String> {
    let comment = format!("# public key: {public}");
    Zeroizing::new(
        text.split_inclusive('\n')
            .filter(|line| {
                line.trim() != comment
                    && key_in(line).is_none_or(|key| key.to_public().to_string() != public)
            })
            .collect(),
    )
}

/// The text with the key `public` as the first one; `None` if it is not there.
pub(crate) fn with_first(text: &str, public: &str) -> Option<Zeroizing<String>> {
    let key = keys(text).find(|key| key.to_public().to_string() == public)?;
    let rest = without(text, public);
    let rest = rest.strip_prefix(HEADER).unwrap_or(&rest);
    Some(Zeroizing::new(format!("{}{rest}", *text_of(&key))))
}

/// Writes a file only this user can read, completely or not at all.
pub(crate) fn write_private(file: &Path, data: &[u8]) -> Result<(), SecretError> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|error| key_error(dir, error))?;
    }
    let mut temporary = file.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = std::path::PathBuf::from(temporary);
    let written = private_options()
        .create(true)
        .truncate(true)
        .open(&temporary)
        .and_then(|mut out| out.write_all(data).and_then(|()| out.sync_all()))
        .and_then(|()| std::fs::rename(&temporary, file));
    written.map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        key_error(file, error)
    })
}

/// Options for writing a file that belongs to this user alone. (On Windows
/// the user's profile folder sees to that.)
pub(crate) fn private_options() -> std::fs::OpenOptions {
    let mut options = std::fs::OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}
