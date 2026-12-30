//! Security schemes as auth. The addresses of `OAuth` 2 come from the
//! description, everything personal becomes a `{{variable}}`.

use cdog_domain::auth::{Auth, KeyPlacement, OAuth2, OAuth2Grant};
use serde_json::Value;
use url::Url;

use super::schema::Document;
use super::{BASE_URL, skipped};
use crate::import::{Skipped, SkippedKind};

/// Last parts of sign-in URLs next to which the token URL usually is
/// (Keycloak, Entra ID, Okta).
const SIGN_IN_ENDPOINTS: [&str; 2] = ["auth", "authorize"];
/// The last part of that token URL.
const TOKEN_ENDPOINT: &str = "token";
/// The scope that makes a sign-in `OpenID` Connect.
const OPENID_SCOPE: &str = "openid";

/// The security schemes of a description.
pub(super) struct Security<'a> {
    document: &'a Document<'a>,
    /// The server relative addresses belong to.
    server: &'a str,
}

impl<'a> Security<'a> {
    pub(super) fn new(document: &'a Document<'a>, server: &'a str) -> Self {
        Self { document, server }
    }

    /// The auth of a `security` list: [`Auth::None`] for an empty list,
    /// `None` if there is no list or nothing in it has a counterpart (then
    /// that is reported). The first scheme that has one is used; `{}` means
    /// that auth is optional.
    pub(super) fn auth(
        &self,
        security: Option<&Value>,
        item: &str,
        skipped: &mut Vec<Skipped>,
    ) -> Option<Auth> {
        let schemes: Vec<(&String, &Value)> = security?
            .as_array()?
            .iter()
            .filter_map(Value::as_object)
            .flatten()
            .collect();
        if schemes.is_empty() {
            return Some(Auth::None);
        }
        let known = schemes
            .into_iter()
            .filter_map(|(name, scopes)| Some((self.document.scheme(name)?, scopes)));
        self.first(known, item, skipped)
    }

    /// The first security scheme that has a counterpart, for descriptions
    /// that only declare it.
    pub(super) fn declared(&self, item: &str, skipped: &mut Vec<Skipped>) -> Option<Auth> {
        let schemes = self.document.schemes().map(|scheme| (scheme, &Value::Null));
        self.first(schemes, item, skipped)
    }

    fn first<'v>(
        &self,
        schemes: impl Iterator<Item = (&'v Value, &'v Value)>,
        item: &str,
        skipped: &mut Vec<Skipped>,
    ) -> Option<Auth> {
        let mut without_counterpart = Vec::new();
        for (scheme, scopes) in schemes {
            match self.scheme(scheme, scopes) {
                Ok((auth, note)) => {
                    // The same for every operation: said once.
                    let known = |note: &SkippedKind| skipped.iter().any(|had| had.what == *note);
                    if let Some(note) = note.filter(|note| !known(note)) {
                        skipped.push(super::skipped(item, note));
                    }
                    return Some(auth);
                }
                Err(kind) => without_counterpart.push(kind),
            }
        }
        let kind = without_counterpart.into_iter().next()?;
        skipped.push(skipped_auth(item, kind));
        None
    }

    /// The auth of a scheme with the `scopes` an operation requires, and
    /// what the user has to look at; else what kind it is.
    fn scheme(
        &self,
        scheme: &Value,
        scopes: &Value,
    ) -> Result<(Auth, Option<SkippedKind>), String> {
        let scheme = self.document.resolve(scheme);
        let text = |key: &str| scheme.get(key).and_then(Value::as_str).unwrap_or_default();
        let http = text("scheme").to_ascii_lowercase();
        let auth = match (text("type"), http.as_str()) {
            ("http", "basic") => Auth::Basic {
                username: "{{username}}".into(),
                password: "{{password}}".into(),
            },
            ("http", "digest") => Auth::Digest {
                username: "{{username}}".into(),
                password: "{{password}}".into(),
            },
            ("http", "bearer") => Auth::Bearer {
                token: "{{token}}".into(),
            },
            ("apiKey", _) => Auth::ApiKey {
                name: text("name").to_owned(),
                value: "{{apiKey}}".into(),
                placement: match text("in") {
                    "query" => KeyPlacement::Query,
                    "header" => KeyPlacement::Header,
                    other => return Err(format!("apiKey in {other}")),
                },
            },
            ("oauth2", _) => {
                return self
                    .oauth2(scheme, scopes)
                    .map(|(oauth, note)| (Auth::OAuth2(oauth), note))
                    .ok_or_else(|| "oauth2".to_owned());
            }
            ("openIdConnect", _) => {
                let oauth = OAuth2 {
                    grant: OAuth2Grant::AuthorizationCode,
                    scope: with_openid(&joined(scopes)),
                    ..client()
                };
                let address = self.absolute(text("openIdConnectUrl"));
                return Ok((
                    Auth::OAuth2(oauth),
                    Some(SkippedKind::OpenIdConnect(address)),
                ));
            }
            (kind, "") => return Err(kind.to_owned()),
            (kind, http) => return Err(format!("{kind} {http}")),
        };
        Ok((auth, None))
    }

    /// An `oauth2` scheme by the first of its flows the app knows: client
    /// credentials (no user needed), signing in in the browser, name and
    /// password. The outdated implicit flow becomes a sign-in in the browser.
    fn oauth2(&self, scheme: &Value, scopes: &Value) -> Option<(OAuth2, Option<SkippedKind>)> {
        let flow = |name: &str| scheme.get("flows")?.get(name);
        let address = |flow: &Value, key: &str| {
            flow.get(key)
                .and_then(Value::as_str)
                .filter(|url| !url.trim().is_empty())
                .map(|url| self.absolute(url.trim()))
        };
        let base = OAuth2 {
            scope: joined(scopes),
            ..client()
        };
        if let Some(token_url) =
            flow("clientCredentials").and_then(|flow| address(flow, "tokenUrl"))
        {
            return Some((OAuth2 { token_url, ..base }, None));
        }
        let any_token_url = || {
            ["authorizationCode", "password"]
                .iter()
                .find_map(|name| address(flow(name)?, "tokenUrl"))
        };
        let browser = ["authorizationCode", "implicit"]
            .iter()
            .find_map(|name| address(flow(name)?, "authorizationUrl"));
        if let Some(auth_url) = browser {
            let given = any_token_url();
            let note = given.is_none();
            let token_url = given
                .or_else(|| token_url_next_to(&auth_url))
                .unwrap_or_default();
            let note = note.then(|| SkippedKind::TokenUrl(token_url.clone()));
            let oauth = OAuth2 {
                grant: OAuth2Grant::AuthorizationCode,
                auth_url,
                token_url,
                ..base
            };
            return Some((oauth, note));
        }
        let oauth = OAuth2 {
            grant: OAuth2Grant::Password,
            token_url: any_token_url()?,
            username: "{{username}}".into(),
            password: "{{password}}".into(),
            ..base
        };
        Some((oauth, None))
    }

    /// `url`; a relative one (`token`, `/oauth/token`) belongs to the
    /// server, and follows `{{baseUrl}}` if it is below it.
    fn absolute(&self, url: &str) -> String {
        if url.is_empty() || url.contains("://") {
            return url.to_owned();
        }
        let base = format!("{}/", self.server.trim_end_matches('/'));
        let Some(joined) = Url::parse(&base).ok().and_then(|base| base.join(url).ok()) else {
            return url.to_owned();
        };
        match joined.as_str().strip_prefix(&base) {
            Some(path) => format!("{{{{{BASE_URL}}}}}/{path}"),
            None => joined.into(),
        }
    }
}

/// The client as variables: the description does not know it.
fn client() -> OAuth2 {
    OAuth2 {
        client_id: "{{clientId}}".into(),
        client_secret: "{{clientSecret}}".into(),
        ..OAuth2::default()
    }
}

fn joined(scopes: &Value) -> String {
    let scopes: Vec<&str> = scopes
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    scopes.join(" ")
}

fn with_openid(scope: &str) -> String {
    if scope.split(' ').any(|scope| scope == OPENID_SCOPE) {
        scope.to_owned()
    } else {
        format!("{OPENID_SCOPE} {scope}").trim_end().to_owned()
    }
}

/// The token URL where most servers have it: `…/token` next to `…/auth` or
/// `…/authorize`.
fn token_url_next_to(auth_url: &str) -> Option<String> {
    let path = auth_url.split(['?', '#']).next()?;
    let (folder, last) = path.trim_end_matches('/').rsplit_once('/')?;
    SIGN_IN_ENDPOINTS
        .contains(&last)
        .then(|| format!("{folder}/{TOKEN_ENDPOINT}"))
}

fn skipped_auth(item: &str, kind: String) -> Skipped {
    skipped(item, SkippedKind::Auth(kind))
}

#[cfg(test)]
#[path = "../tests/openapi_security.rs"]
mod tests;
