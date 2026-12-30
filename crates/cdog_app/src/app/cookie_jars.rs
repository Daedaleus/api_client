//! The cookie jars in memory and their encrypted copies on disk.
//!
//! A jar is read when it is first needed and written after a request or an
//! edit changed it. Cookies are credentials (a session cookie signs its
//! owner in), so a jar is encrypted for the user's own key before the
//! [`CookieStore`](crate::ports::CookieStore) gets it. Session cookies are
//! kept too: for an API client the login is the point of keeping cookies.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use cdog_domain::cookie::{Cookie, CookieJar, UnixSeconds};
use serde::{Deserialize, Serialize};

use super::App;
use crate::event::AppEvent;
use crate::ports::{
    BrowserLogin, CollectionStore, CookieStoreError, HistoryStore, HttpSender, ScriptAssist,
    ScriptRunner, SecretValues, SecretVault, SettingsStore, SharedCookieJar,
};
use crate::signing::unix_now;
use crate::text::UserText;
use crate::view::SendContext;

/// The name of the jar for requests outside a collection; a collection's
/// jar is named by its id.
const NO_COLLECTION: &str = "no-collection";
/// The key of the jar in its encrypted values.
const COOKIES: &str = "cookies";
/// Version of the stored form.
const VERSION: u32 = 1;

/// Jars by collection (`None`: requests outside a collection).
pub(super) type CookieJars = Mutex<HashMap<Option<String>, KeptJar>>;

/// A jar in use and what its copy on disk holds.
#[derive(Clone, Default)]
pub(super) struct KeptJar {
    pub(super) jar: SharedCookieJar,
    /// As last read or written. Locked while writing, so two requests that
    /// end at the same time cannot write an older state over a newer one.
    saved: Arc<Mutex<CookieJar>>,
}

#[derive(Serialize, Deserialize)]
struct StoredJar {
    version: u32,
    cookies: Vec<StoredCookie>,
}

#[derive(Serialize, Deserialize)]
struct StoredCookie {
    name: String,
    value: String,
    domain: String,
    host_only: bool,
    path: String,
    expires: Option<UnixSeconds>,
    secure: bool,
    http_only: bool,
}

impl<H, S, V, B, R, A, Y, Z> App<H, S, V, B, R, A, Y, Z>
where
    H: HttpSender,
    S: CollectionStore,
    V: SecretVault,
    B: BrowserLogin,
    R: ScriptRunner,
    A: ScriptAssist,
    Y: HistoryStore,
    Z: SettingsStore,
{
    /// The cookie jar of a collection (`None`: outside a collection), read
    /// from disk when first needed.
    pub(super) fn cookie_jar(&self, collection: Option<&str>) -> SharedCookieJar {
        self.kept_jar(collection).jar
    }

    /// Writes the jar if it changed since it was read or written; why that
    /// failed is told to subscribers.
    pub(super) fn keep_cookies(&self, collection: Option<&str>) {
        if self.is_unsaved(collection) {
            return;
        }
        let kept = self.kept_jar(collection);
        let mut saved = kept.saved.lock().unwrap_or_else(PoisonError::into_inner);
        let now = {
            let jar = kept.jar.lock().unwrap_or_else(PoisonError::into_inner);
            if *jar == *saved {
                return;
            }
            jar.clone()
        };
        match self.write_jar(jar_name(collection), &now) {
            Ok(()) => *saved = now,
            Err(error) => self.report_cookies(error),
        }
    }

    /// Drops the jar of a closed collection from memory; its copy on disk
    /// stays for the next time the collection is opened.
    pub(super) fn forget_cookies(&self, state_key: &str) {
        self.inner
            .cookie_jars
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&Some(state_key.to_owned()));
    }

    fn kept_jar(&self, collection: Option<&str>) -> KeptJar {
        self.inner
            .cookie_jars
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(collection.map(str::to_owned))
            .or_insert_with(|| self.read_jar(collection))
            .clone()
    }

    /// The jar as kept on disk. One that cannot be read is set aside and
    /// reported, and the requests start without cookies.
    fn read_jar(&self, collection: Option<&str>) -> KeptJar {
        if collection.is_some_and(SendContext::is_session) {
            return KeptJar::default();
        }
        let name = jar_name(collection);
        let store = &self.inner.cookies;
        let jar = store
            .load(name)
            .map_err(|error| error.user_text())
            .and_then(|data| data.map_or_else(|| Ok(CookieJar::new()), |data| self.open_jar(&data)))
            .unwrap_or_else(|error| {
                self.report_cookies(error);
                if let Err(error) = store.set_aside(name) {
                    self.report_cookies(error.user_text());
                }
                CookieJar::new()
            });
        KeptJar {
            jar: Arc::new(Mutex::new(jar.clone())),
            saved: Arc::new(Mutex::new(jar)),
        }
    }

    fn open_jar(&self, data: &[u8]) -> Result<CookieJar, UserText> {
        let damaged = |detail: String| CookieStoreError(detail).user_text();
        let mut values = self
            .inner
            .vault
            .decrypt(data)
            .map_err(|error| error.user_text())?;
        let text = values
            .remove(COOKIES)
            .ok_or_else(|| damaged(format!("no {COOKIES}")))?;
        let stored: StoredJar =
            serde_json::from_str(&text).map_err(|error| damaged(error.to_string()))?;
        if stored.version != VERSION {
            return Err(damaged(format!("unknown version {}", stored.version)));
        }
        let now = unix_now();
        let mut jar = CookieJar::new();
        for cookie in stored.cookies {
            jar.set(cookie.into(), now);
        }
        Ok(jar)
    }

    fn write_jar(&self, name: &str, jar: &CookieJar) -> Result<(), UserText> {
        let cookies: Vec<StoredCookie> = jar.cookies(unix_now()).map(StoredCookie::from).collect();
        if cookies.is_empty() {
            return self
                .inner
                .cookies
                .remove(name)
                .map_err(|error| error.user_text());
        }
        let stored = StoredJar {
            version: VERSION,
            cookies,
        };
        let text = serde_json::to_string(&stored)
            .map_err(|error| CookieStoreError(error.to_string()).user_text())?;
        let vault = &self.inner.vault;
        let data = vault
            .own_recipient()
            .and_then(|own| {
                vault.encrypt(&SecretValues::from([(COOKIES.to_owned(), text)]), &[own])
            })
            .map_err(|error| error.user_text())?;
        self.inner
            .cookies
            .save(name, &data)
            .map_err(|error| error.user_text())
    }

    fn report_cookies(&self, error: UserText) {
        // Nobody listening is fine.
        let _ = self.inner.events.send(AppEvent::CookiesNotKept { error });
    }

    /// Whether the collection is an import that is not saved yet: it gets
    /// a new life under another folder or none, so nothing is kept for it.
    /// Nor for the session of a compared role.
    fn is_unsaved(&self, collection: Option<&str>) -> bool {
        collection
            .and_then(|id| id.parse().ok())
            .is_some_and(|id| self.temporary().contains(&id))
            || collection.is_some_and(SendContext::is_session)
    }
}

fn jar_name(collection: Option<&str>) -> &str {
    collection.unwrap_or(NO_COLLECTION)
}

impl From<&Cookie> for StoredCookie {
    fn from(cookie: &Cookie) -> Self {
        let cookie = cookie.clone();
        Self {
            name: cookie.name,
            value: cookie.value,
            domain: cookie.domain,
            host_only: cookie.host_only,
            path: cookie.path,
            expires: cookie.expires,
            secure: cookie.secure,
            http_only: cookie.http_only,
        }
    }
}

impl From<StoredCookie> for Cookie {
    fn from(cookie: StoredCookie) -> Self {
        Self {
            name: cookie.name,
            value: cookie.value,
            domain: cookie.domain,
            host_only: cookie.host_only,
            path: cookie.path,
            expires: cookie.expires,
            secure: cookie.secure,
            http_only: cookie.http_only,
        }
    }
}

#[cfg(test)]
#[path = "../tests/app_cookie_jars.rs"]
mod tests;
