//! Test double for the secret vault: "encrypts" into readable JSON that
//! names its recipients, so tests can check who could decrypt what.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::lock;
use crate::ports::{KeyOrigin, KeySource, SecretError, SecretValues, SecretVault, UserKey};

/// A [`SecretVault`] whose private keys are the public ones with
/// [`FakeVault::PRIVATE`] in front; a key file's path is its content.
#[derive(Debug)]
pub struct FakeVault {
    keys: Mutex<Vec<String>>,
    fail_next: Mutex<Option<SecretError>>,
}

#[derive(Serialize, Deserialize)]
struct Sealed {
    recipients: Vec<String>,
    values: SecretValues,
}

impl FakeVault {
    /// The own public key of every `FakeVault::default()`.
    pub const OWN_KEY: &str = "age1me";
    /// What the private key of `age1x` starts with (`private:age1x`).
    pub const PRIVATE: &str = "private:";

    /// A vault whose own public key is `key`.
    #[must_use]
    pub fn with_key(key: &str) -> Self {
        Self {
            keys: Mutex::new(vec![key.to_owned()]),
            fail_next: Mutex::new(None),
        }
    }

    /// Makes the next call fail with `error`.
    pub fn fail_next(&self, error: SecretError) {
        *lock(&self.fail_next) = Some(error);
    }

    /// "Encrypts" `values` for `recipients` without a vault (test data).
    #[must_use]
    pub fn seal(values: &SecretValues, recipients: &[&str]) -> Vec<u8> {
        let sealed = Sealed {
            recipients: recipients.iter().map(|&r| r.to_owned()).collect(),
            values: values.clone(),
        };
        serde_json::to_vec(&sealed).unwrap_or_default()
    }

    fn check_failure(&self) -> Result<(), SecretError> {
        lock(&self.fail_next).take().map_or(Ok(()), Err)
    }
}

impl Default for FakeVault {
    fn default() -> Self {
        Self::with_key(Self::OWN_KEY)
    }
}

impl SecretVault for FakeVault {
    fn own_recipient(&self) -> Result<String, SecretError> {
        self.check_failure()?;
        lock(&self.keys).first().cloned().ok_or(SecretError::NoKey)
    }

    fn check_recipient(&self, recipient: &str) -> Result<(), SecretError> {
        if recipient.starts_with("age1") {
            Ok(())
        } else {
            Err(SecretError::InvalidRecipient(recipient.to_owned()))
        }
    }

    fn encrypt(
        &self,
        values: &SecretValues,
        recipients: &[String],
    ) -> Result<Vec<u8>, SecretError> {
        self.check_failure()?;
        if recipients.is_empty() {
            return Err(SecretError::NoRecipients);
        }
        for recipient in recipients {
            self.check_recipient(recipient)?;
        }
        let recipients: Vec<&str> = recipients.iter().map(String::as_str).collect();
        Ok(Self::seal(values, &recipients))
    }

    fn decrypt(&self, data: &[u8]) -> Result<SecretValues, SecretError> {
        self.check_failure()?;
        let sealed: Sealed = serde_json::from_slice(data)
            .map_err(|error| SecretError::Damaged(error.to_string()))?;
        let keys = lock(&self.keys);
        if sealed.recipients.iter().any(|known| keys.contains(known)) {
            Ok(sealed.values)
        } else {
            Err(SecretError::NoKey)
        }
    }

    fn keys(&self) -> Result<Vec<UserKey>, SecretError> {
        self.check_failure()?;
        let user_key = |(index, public): (usize, &String)| UserKey {
            public: public.clone(),
            origin: if index == 0 {
                KeyOrigin::Own
            } else {
                KeyOrigin::ImportedAge
            },
        };
        Ok(lock(&self.keys).iter().enumerate().map(user_key).collect())
    }

    fn import_key(
        &self,
        source: KeySource<'_>,
        passphrase: Option<&str>,
    ) -> Result<(), SecretError> {
        let text = match source {
            KeySource::Text(text) => text.to_owned(),
            KeySource::File(path) => path.to_string_lossy().into_owned(),
        };
        let public = text
            .strip_prefix(Self::PRIVATE)
            .ok_or(SecretError::NotAPrivateKey)?;
        if public.contains("protected") && passphrase.is_none() {
            return Err(SecretError::PassphraseNeeded);
        }
        lock(&self.keys).push(public.to_owned());
        Ok(())
    }

    fn use_as_own_key(&self, public: &str) -> Result<(), SecretError> {
        let mut keys = lock(&self.keys);
        let index = keys
            .iter()
            .position(|key| key == public)
            .ok_or(SecretError::NoSuchKey)?;
        keys[..=index].rotate_right(1);
        Ok(())
    }

    fn remove_key(&self, public: &str) -> Result<(), SecretError> {
        let mut keys = lock(&self.keys);
        match keys.iter().position(|key| key == public) {
            Some(index) if index > 0 => {
                keys.remove(index);
                Ok(())
            }
            _ => Err(SecretError::NoSuchKey),
        }
    }
}
