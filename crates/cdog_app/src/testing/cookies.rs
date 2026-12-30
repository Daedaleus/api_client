//! Test double for the kept cookie jars.

use std::collections::HashMap;
use std::sync::Mutex;

use super::lock;
use crate::ports::{CookieStore, CookieStoreError};

/// A [`CookieStore`] in memory; counts saves, and
/// [`MemoryCookies::failing`] makes every call fail.
#[derive(Debug, Default)]
pub struct MemoryCookies {
    jars: Mutex<HashMap<String, Vec<u8>>>,
    aside: Mutex<Vec<Vec<u8>>>,
    saves: Mutex<usize>,
    fail: Mutex<Option<String>>,
}

impl MemoryCookies {
    /// Without any jar.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// From now on every call fails with `message`.
    pub fn failing(&self, message: &str) {
        *lock(&self.fail) = Some(message.to_owned());
    }

    /// Puts `data` where `jar` is kept.
    pub fn put(&self, jar: &str, data: &[u8]) {
        lock(&self.jars).insert(jar.to_owned(), data.to_vec());
    }

    /// What is kept as `jar`.
    #[must_use]
    pub fn kept(&self, jar: &str) -> Option<Vec<u8>> {
        lock(&self.jars).get(jar).cloned()
    }

    /// What was set aside.
    #[must_use]
    pub fn aside(&self) -> Vec<Vec<u8>> {
        lock(&self.aside).clone()
    }

    /// How often a jar was saved.
    #[must_use]
    pub fn saves(&self) -> usize {
        *lock(&self.saves)
    }

    fn check(&self) -> Result<(), CookieStoreError> {
        lock(&self.fail)
            .clone()
            .map_or(Ok(()), |message| Err(CookieStoreError(message)))
    }
}

impl CookieStore for MemoryCookies {
    fn load(&self, jar: &str) -> Result<Option<Vec<u8>>, CookieStoreError> {
        self.check()?;
        Ok(self.kept(jar))
    }

    fn save(&self, jar: &str, data: &[u8]) -> Result<(), CookieStoreError> {
        self.check()?;
        *lock(&self.saves) += 1;
        self.put(jar, data);
        Ok(())
    }

    fn remove(&self, jar: &str) -> Result<(), CookieStoreError> {
        self.check()?;
        lock(&self.jars).remove(jar);
        Ok(())
    }

    fn set_aside(&self, jar: &str) -> Result<(), CookieStoreError> {
        self.check()?;
        let data = lock(&self.jars).remove(jar);
        lock(&self.aside).extend(data);
        Ok(())
    }
}
