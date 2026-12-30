//! Import from a URL: downloads a collection or description, with a login
//! if the server asks for one.

use cdog_domain::exchange::{Header, ResolvedRequest, Response};
use cdog_domain::protocol::{HttpMethod, StatusClass, auth_scheme, header};
use cdog_interchange::{ImportFiles, Imported};
use url::Url;

use super::App;
use crate::command::CommandAck;
use crate::error::AppError;
use crate::ports::{BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretVault};
use crate::ports::{HistoryStore, ScriptAssist, SettingsStore};
use crate::resolve::{basic_credentials, resolve_url};
use crate::view::LoginView;

/// What an import from a URL asks for: the formats it reads, JSON first.
const IMPORT_ACCEPT: &str = "application/json, application/yaml;q=0.9, */*;q=0.5";

/// Parts of query parameter names that suggest a secret value.
const SECRET_NAMES: [&str; 7] = [
    "token",
    "key",
    "secret",
    "password",
    "auth",
    "sig",
    "credential",
];

/// Where an import was downloaded from.
pub(super) struct Download<'a> {
    /// The address to remember for updates.
    pub url: Url,
    /// The login the user entered for it.
    pub login: Option<&'a LoginView>,
}

/// The server wants to know who asks.
const UNAUTHORIZED: u16 = 401;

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
    /// Downloads a Postman collection or an `OpenAPI` description from
    /// `url` and opens it as an unsaved collection. Relative servers of the
    /// description are resolved against `url`. Nothing is sent but a plain
    /// `GET` of the address the user entered, with `login` as HTTP Basic.
    /// The login is kept only if it says so, encrypted in the collection; one
    /// that is part of `url` never is.
    ///
    /// # Errors
    /// If the address is invalid, the server asks for a (different) login
    /// ([`AppError::LoginRequired`]), nothing usable arrives or the text is
    /// no known format.
    pub async fn import_from_url(
        &self,
        url: &str,
        login: Option<&LoginView>,
    ) -> Result<CommandAck, AppError> {
        let (imported, url) = self.download(url, login).await?;
        self.store_import(&imported, None, Some(Download { url, login }))
    }

    /// What is at `url`, and the address to remember for updates.
    pub(super) async fn download(
        &self,
        url: &str,
        login: Option<&LoginView>,
    ) -> Result<(Imported, Url), AppError> {
        let url = resolve_url(url)?;
        let public_url = without_login(&url);
        let text = self.fetch(&url, login).await?;
        let mut files = ImportFiles::new(&text, public_url.clone())?;
        // Other parts of the description, on the same server only. A missing
        // one does not stop the import but is pointed out.
        while let Some(location) = files.next_wanted() {
            let address = with_login_of(&url, &location);
            if let Ok(text) = self.fetch(&address, login).await {
                files.add(location, &text);
            }
        }
        Ok((files.import()?, remembered(public_url)))
    }

    /// The text at `url`, with `login` as HTTP Basic.
    async fn fetch(&self, url: &Url, login: Option<&LoginView>) -> Result<String, AppError> {
        let public_url = without_login(url);
        let mut headers = vec![Header::new(header::ACCEPT, IMPORT_ACCEPT)];
        if let Some(login) = login {
            let credentials = basic_credentials(&login.username, &login.password);
            headers.push(Header::new(header::AUTHORIZATION, credentials));
        }
        let request = ResolvedRequest {
            transport: cdog_domain::transport::EffectiveTransport::default(),
            method: HttpMethod::Get,
            // A login in the address is sent by the HTTP adapter; an
            // entered one replaces it.
            url: if login.is_some() {
                public_url.clone()
            } else {
                url.clone()
            },
            headers,
            body: None,
            verify_tls: true,
            protos: None,
        };
        let response = self
            .inner
            .http
            // An import is no request of a collection: no cookies.
            .send(request, None)
            .await
            .map_err(|error| AppError::Download(error.to_string()))?;
        if response.status.as_u16() == UNAUTHORIZED && accepts_basic(&response) {
            let host = public_url.host_str().unwrap_or_default().to_owned();
            return Err(AppError::LoginRequired(host));
        }
        if response.status.class() != StatusClass::Success {
            return Err(AppError::Download(format!(
                "status {}",
                response.status.as_u16()
            )));
        }
        Ok(String::from_utf8_lossy(&response.body).into_owned())
    }
}

/// `url` without user name and password.
fn without_login(url: &Url) -> Url {
    let mut url = url.clone();
    // Fails only for addresses without a host, which have no login either.
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url
}

/// `location` with the user name and password that are part of `url`.
fn with_login_of(url: &Url, location: &Url) -> Url {
    let mut location = location.clone();
    // Fails only for addresses without a host.
    let _ = location.set_username(url.username());
    let _ = location.set_password(url.password());
    location
}

/// The address as it is stored in the collection, which may be shared:
/// without fragment, and without the query if it looks like it holds a
/// secret.
fn remembered(mut url: Url) -> Url {
    url.set_fragment(None);
    let secret = url.query_pairs().any(|(name, _)| {
        let name = name.to_ascii_lowercase();
        SECRET_NAMES.iter().any(|secret| name.contains(secret))
    });
    if secret {
        url.set_query(None);
    }
    url
}

/// Whether a user name and password can answer the 401: the server offers
/// Basic, or does not say what it wants.
fn accepts_basic(response: &Response) -> bool {
    let mut challenges = response
        .headers
        .iter()
        .filter(|header| header.name.eq_ignore_ascii_case(header::WWW_AUTHENTICATE))
        .peekable();
    challenges.peek().is_none()
        || challenges
            .flat_map(|header| header.value.split(','))
            .filter_map(|part| part.split_whitespace().next())
            .any(|scheme| scheme.eq_ignore_ascii_case(auth_scheme::BASIC))
}

#[cfg(test)]
#[path = "../tests/app_import_url.rs"]
mod tests;
