//! The cookie manager: lists, edits, deletes and clears the cookies of a
//! jar (see `cookie_jars`) – one per open collection and one for requests
//! outside a collection.

use std::sync::PoisonError;

use cdog_domain::cookie::CookieJar;

use super::App;
use crate::command::{CommandAck, QueryResult};
use crate::error::AppError;
use crate::ports::{
    BrowserLogin, CollectionStore, HistoryStore, HttpSender, ScriptAssist, ScriptRunner,
    SecretVault, SettingsStore,
};
use crate::signing::unix_now;
use crate::view::{CookieKeyView, CookieView};

impl<
    H: HttpSender,
    S: CollectionStore,
    V: SecretVault,
    B: BrowserLogin,
    R: ScriptRunner,
    A: ScriptAssist,
    Y: HistoryStore,
    Z: SettingsStore,
> App<H, S, V, B, R, A, Y, Z>
{
    pub(super) fn query_cookies(
        &self,
        collection_id: Option<&str>,
    ) -> Result<QueryResult, AppError> {
        Ok(QueryResult::Cookies {
            cookies: self.with_jar(collection_id, |_| ())?,
        })
    }

    /// Adds a cookie or replaces `original` (an edit may change name,
    /// domain or path).
    pub(super) fn save_cookie(
        &self,
        collection_id: Option<&str>,
        original: Option<&CookieKeyView>,
        cookie: &CookieView,
    ) -> Result<CommandAck, AppError> {
        let cookie = cookie.to_cookie();
        cookie.check()?;
        let cookies = self.with_jar(collection_id, |jar| {
            if let Some(original) = original {
                jar.remove(&original.domain, &original.path, &original.name);
            }
            jar.set(cookie, unix_now());
        })?;
        Ok(CommandAck::CookiesChanged { cookies })
    }

    pub(super) fn delete_cookie(
        &self,
        collection_id: Option<&str>,
        cookie: &CookieKeyView,
    ) -> Result<CommandAck, AppError> {
        let cookies = self.with_jar(collection_id, |jar| {
            jar.remove(&cookie.domain, &cookie.path, &cookie.name);
        })?;
        Ok(CommandAck::CookiesChanged { cookies })
    }

    pub(super) fn clear_cookies(
        &self,
        collection_id: Option<&str>,
    ) -> Result<CommandAck, AppError> {
        let cookies = self.with_jar(collection_id, CookieJar::clear)?;
        Ok(CommandAck::CookiesChanged { cookies })
    }

    /// Changes the jar of an open collection (or the one outside
    /// collections) and returns its cookies that have not expired.
    fn with_jar(
        &self,
        collection_id: Option<&str>,
        change: impl FnOnce(&mut CookieJar),
    ) -> Result<Vec<CookieView>, AppError> {
        if let Some(id) = collection_id {
            self.current(id)?;
        }
        let shared = self.cookie_jar(collection_id);
        let cookies = {
            let mut jar = shared.lock().unwrap_or_else(PoisonError::into_inner);
            change(&mut jar);
            jar.cookies(unix_now())
                .map(CookieView::from_cookie)
                .collect()
        };
        self.keep_cookies(collection_id);
        Ok(cookies)
    }
}

#[cfg(test)]
#[path = "../tests/app_cookies.rs"]
mod tests;
