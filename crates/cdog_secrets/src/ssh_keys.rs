//! SSH keys: those in `~/.ssh`, and imported ones in the folder `keys` next
//! to the own key file. An imported key stays as it was (encrypted, if it
//! was); its passphrase lies beside it, encrypted for the user's own key.

use std::path::{Path, PathBuf};

use age::secrecy::SecretString;
use age::ssh;

use crate::BoxedIdentity;

/// Names tried in `~/.ssh`.
const DEFAULT_NAMES: [&str; 2] = ["id_ed25519", "id_rsa"];
const FOLDER: &str = "keys";
const KEY_EXTENSION: &str = "key";
pub(crate) const PASSPHRASE_EXTENSION: &str = "passphrase.age";
/// How much of the public key's end names its file.
const NAME_LENGTH: usize = 24;

/// An SSH key on disk.
pub(crate) struct SshKey {
    /// The private key's file.
    pub file: PathBuf,
    /// The key; may be encrypted.
    pub key: ssh::Identity,
    /// Its public key.
    pub public: String,
}

impl SshKey {
    fn read(file: PathBuf) -> Option<Self> {
        let key = parse(&std::fs::read(&file).ok()?)?;
        let public = ssh::Recipient::try_from(key.clone()).ok()?.to_string();
        Some(Self { file, key, public })
    }

    /// Where the passphrase of an encrypted key is kept.
    pub fn passphrase_file(&self) -> PathBuf {
        self.file.with_extension(PASSPHRASE_EXTENSION)
    }

    /// The key for decrypting, with the passphrase if it needs one.
    pub fn identity(self, passphrase: Option<&str>) -> Option<BoxedIdentity> {
        match (&self.key, passphrase) {
            (ssh::Identity::Unencrypted(_), _) => Some(Box::new(self.key)),
            (ssh::Identity::Encrypted(_), Some(passphrase)) => Some(Box::new(
                self.key.with_callbacks(Passphrase::new(passphrase)),
            )),
            _ => None,
        }
    }
}

pub(crate) fn parse(data: &[u8]) -> Option<ssh::Identity> {
    ssh::Identity::from_buffer(data, None).ok()
}

/// The unencrypted keys in `~/.ssh`. Missing, encrypted and unsupported ones
/// are skipped: they are optional, and an encrypted one can be imported.
pub(crate) fn in_ssh_folder(dir: &Path) -> impl Iterator<Item = SshKey> {
    DEFAULT_NAMES
        .into_iter()
        .filter_map(|name| SshKey::read(dir.join(name)))
        .filter(|key| matches!(key.key, ssh::Identity::Unencrypted(_)))
}

/// The folder of imported keys that belongs to an own key file.
fn folder(identity_file: &Path) -> PathBuf {
    identity_file.with_file_name(FOLDER)
}

/// The imported keys, sorted by file name.
pub(crate) fn imported(identity_file: &Path) -> Vec<SshKey> {
    let Ok(entries) = std::fs::read_dir(folder(identity_file)) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|file| file.extension().is_some_and(|end| end == KEY_EXTENSION))
        .collect();
    files.sort();
    files.into_iter().filter_map(SshKey::read).collect()
}

/// Where the key with this public key is kept once imported.
pub(crate) fn file_for(identity_file: &Path, public: &str) -> PathBuf {
    let letters: Vec<char> = public.chars().filter(char::is_ascii_alphanumeric).collect();
    let name: String = letters[letters.len().saturating_sub(NAME_LENGTH)..]
        .iter()
        .collect();
    folder(identity_file).join(format!("ssh-{name}.{KEY_EXTENSION}"))
}

/// Answers age's question for the passphrase of an SSH key.
#[derive(Clone)]
pub(crate) struct Passphrase(SecretString);

impl Passphrase {
    pub fn new(passphrase: &str) -> Self {
        Self(SecretString::from(passphrase.to_owned()))
    }
}

impl age::Callbacks for Passphrase {
    fn display_message(&self, _message: &str) {}
    fn confirm(&self, _message: &str, _yes: &str, _no: Option<&str>) -> Option<bool> {
        None
    }
    fn request_public_string(&self, _description: &str) -> Option<String> {
        None
    }
    fn request_passphrase(&self, _description: &str) -> Option<SecretString> {
        Some(self.0.clone())
    }
}
