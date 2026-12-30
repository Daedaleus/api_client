//! Looks up whether there is a newer version of the app.

use std::time::Duration;

use cdog_domain::exchange::ResolvedRequest;
use cdog_domain::protocol::{HttpMethod, StatusClass, header};
use cdog_domain::transport::EffectiveTransport;
use url::Url;

use super::App;
use crate::about::{VERSION, newer_version};
use crate::error::AppError;
use crate::ports::{BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretVault};
use crate::ports::{HistoryStore, ScriptAssist, SettingsStore};

/// Nobody waits for the answer, so it may not take long.
const TIMEOUT: Duration = Duration::from_secs(10);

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
    /// The newest version, if it is newer than this one. Asks
    /// `latest_release` (see [`crate::about::latest_release`]) where it
    /// redirects to; nothing is sent but this one `HEAD` request, through
    /// the proxy of the settings. Called only if the user has not switched
    /// it off.
    ///
    /// # Errors
    /// If the page cannot be reached or does not redirect.
    pub async fn check_version(&self, latest_release: Url) -> Result<Option<String>, AppError> {
        let request = ResolvedRequest {
            transport: EffectiveTransport {
                follow_redirects: false,
                timeout: TIMEOUT,
                cookies: false,
            },
            method: HttpMethod::Head,
            url: latest_release,
            headers: Vec::new(),
            body: None,
            verify_tls: true,
            protos: None,
        };
        let response = self
            .inner
            .http
            .send(request, None)
            .await
            .map_err(|error| AppError::Download(error.to_string()))?;
        match response.header(header::LOCATION) {
            Some(release) if response.status.class() == StatusClass::Redirection => {
                Ok(newer_version(release, VERSION))
            }
            _ => Err(AppError::Download(format!(
                "status {}",
                response.status.as_u16()
            ))),
        }
    }
}

#[cfg(test)]
#[path = "../tests/app_version_check.rs"]
mod tests;
