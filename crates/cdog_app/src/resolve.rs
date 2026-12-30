//! Turns what the user entered into a [`ResolvedRequest`].

use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use cdog_domain::auth::{Auth, KeyPlacement};
use cdog_domain::collection::{Body, HeaderEntry};
use cdog_domain::dynamic::{self, DynamicValue};
use cdog_domain::environment::UnresolvedVariable;
use cdog_domain::exchange::{Header, ResolvedRequest};
use cdog_domain::params::{PathParam, fill_path_params};
use cdog_domain::protocol::{HttpMethod, auth_scheme, grpc, header, is_token, signalr};
use cdog_domain::transport::EffectiveTransport;
use url::Url;

use crate::error::AppError;
use crate::history::Masking;
use crate::oauth::OAuthClient;
use crate::ports::{PROTOS_FOLDER, SharedCookieJar};
use crate::resolve_body::resolve_body;
use crate::signing::Signer;
use crate::signing::aws::AwsCredentials;

/// Scheme assumed when the user enters a URL without one, as other API
/// clients do.
const DEFAULT_SCHEME: &str = "http://";

/// What a request is for; decides which schemes its URL may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Fetches something over plain HTTP.
    Fetch,
    /// Sent as a request: HTTP or gRPC.
    Send,
    /// Asks a gRPC server what it offers.
    GrpcList,
    /// Opens a WebSocket connection, also to a `SignalR` hub.
    Socket,
}

impl Purpose {
    const fn schemes(self) -> &'static [&'static str] {
        match self {
            Self::Fetch => &["http", "https"],
            Self::Send => &["http", "https", grpc::SCHEME, grpc::SCHEME_TLS],
            Self::GrpcList => &grpc::SCHEMES,
            Self::Socket => &["ws", "wss", signalr::SCHEME, signalr::SCHEME_TLS],
        }
    }
}

/// A request as the user entered it, with the authentication that applies.
pub(crate) struct Entered<'a> {
    pub purpose: Purpose,
    pub method: &'a str,
    pub url: &'a str,
    /// Values of the path variables (`:name`) in `url`.
    pub path_params: &'a [PathParam],
    pub headers: &'a [HeaderEntry],
    pub body: &'a Body,
    pub auth: &'a Auth,
    /// Where relative file paths of the body start (the collection folder).
    pub files_base: Option<&'a Path>,
    /// Check the server's TLS certificate.
    pub verify_tls: bool,
    /// Redirects and time limit that apply.
    pub transport: EffectiveTransport,
}

/// A request ready to send – once an OAuth 2 token, if any, is added.
#[derive(Debug)]
pub(crate) struct Prepared {
    pub request: ResolvedRequest,
    /// Obtain a token with these and send it as bearer authorization.
    pub oauth: Option<OAuthClient>,
    /// Sign the request (AWS) or answer the server's challenge (Digest)
    /// when sending.
    pub signer: Option<Signer>,
    /// What the history must not keep (set by the caller, which knows the
    /// secrets).
    pub masking: Masking,
    /// The jar to send and keep cookies with (set by the caller, which knows
    /// the collection); `None` when cookies are off.
    pub cookies: Option<SharedCookieJar>,
}

/// `text` with every `{{name}}` replaced: by its variable, else by a new
/// dynamic value.
pub(crate) fn fill_in(
    text: &str,
    variables: &HashMap<&str, &str>,
) -> Result<String, UnresolvedVariable> {
    dynamic::fill(text, |name| variables.get(name).copied(), new_value)
}

/// A dynamic value for this moment.
fn new_value(value: DynamicValue) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        });
    let mut random = [0; 16];
    getrandom::fill(&mut random).expect("the operating system's random source works");
    value.value(now, random)
}

/// Validates method, URL and headers as entered and prepares the body.
///
/// Path variables (`:name`) in the URL are replaced by their values, then
/// every `{{name}}` in the URL, header names and values, the body and the
/// authentication is replaced from `variables` or by a dynamic value. Disabled headers and
/// rows without a name are left out. A JSON or text body gets a matching
/// `Content-Type` unless the request sets one itself; likewise the
/// authentication adds its header or query parameter unless the request
/// already has one of that name (what the user typed wins).
pub(crate) fn resolve_request(
    entered: &Entered<'_>,
    variables: &HashMap<&str, &str>,
) -> Result<Prepared, AppError> {
    let fill = |text: &str| fill_in(text, variables);
    let method: HttpMethod = entered.method.trim().parse()?;
    let with_path = fill_path_params(entered.url, |name| {
        entered
            .path_params
            .iter()
            .find(|param| param.name == name)
            .map(|param| fill(&param.value))
            .transpose()
    })?;
    let mut url = resolve_url_for(&fill(&with_path)?, entered.purpose)?;
    let headers: Vec<HeaderEntry> = entered
        .headers
        .iter()
        .filter(|entry| entry.enabled)
        .map(|entry| {
            Ok(HeaderEntry {
                name: fill(&entry.name)?,
                value: fill(&entry.value)?,
                enabled: true,
            })
        })
        .collect::<Result<_, UnresolvedVariable>>()?;
    let mut headers = resolve_headers(&headers)?;
    apply_auth(entered.auth, &mut url, &mut headers, &fill)?;
    let body = resolve_body(entered.body, &mut headers, entered.files_base, &fill)?;
    let oauth = match entered.auth {
        Auth::OAuth2(oauth) => Some(OAuthClient::resolve(oauth, &fill)?),
        _ => None,
    };
    let signer = match entered.auth {
        Auth::Digest { username, password } => Some(Signer::Digest {
            username: fill(username)?,
            password: fill(password)?,
        }),
        Auth::AwsSigV4(aws) => Some(Signer::Aws(AwsCredentials {
            access_key_id: fill(&aws.access_key_id)?.trim().to_owned(),
            secret_access_key: fill(&aws.secret_access_key)?.trim().to_owned(),
            session_token: fill(&aws.session_token)?.trim().to_owned(),
            region: fill(&aws.region)?.trim().to_owned(),
            service: fill(&aws.service)?.trim().to_owned(),
        })),
        _ => None,
    };
    let request = ResolvedRequest {
        transport: entered.transport,
        method,
        url,
        headers,
        body,
        verify_tls: entered.verify_tls,
        protos: entered.files_base.map(|base| base.join(PROTOS_FOLDER)),
    };
    if signer.is_some() && request.is_grpc() {
        return Err(AppError::GrpcAuth);
    }
    Ok(Prepared {
        request,
        oauth,
        signer,
        masking: Masking::default(),
        cookies: None,
    })
}

pub(crate) fn resolve_url(url: &str) -> Result<Url, AppError> {
    resolve_url_for(url, Purpose::Fetch)
}

fn resolve_url_for(url: &str, purpose: Purpose) -> Result<Url, AppError> {
    let url = url.trim();
    if url.is_empty() {
        return Err(AppError::EmptyUrl);
    }
    let with_scheme = if url.contains("://") {
        url.to_owned()
    } else {
        format!("{DEFAULT_SCHEME}{url}")
    };
    let url = Url::parse(&with_scheme).map_err(|error| AppError::InvalidUrl(error.to_string()))?;
    if !purpose.schemes().contains(&url.scheme()) {
        return Err(AppError::UnsupportedScheme(url.scheme().to_owned()));
    }
    Ok(url)
}

fn resolve_headers(entries: &[HeaderEntry]) -> Result<Vec<Header>, AppError> {
    entries
        .iter()
        .filter(|entry| entry.enabled && !entry.name.trim().is_empty())
        .map(|entry| checked_header(entry.name.trim(), &entry.value))
        .collect()
}

fn checked_header(name: &str, value: &str) -> Result<Header, AppError> {
    if is_token(name) && header::is_valid_value(value) {
        Ok(Header::new(name, value))
    } else {
        Err(AppError::InvalidHeader(name.to_owned()))
    }
}

/// The `Authorization` value of HTTP Basic.
pub(crate) fn basic_credentials(username: &str, password: &str) -> String {
    let credentials = BASE64.encode(format!("{username}:{password}"));
    format!("{} {credentials}", auth_scheme::BASIC)
}

/// Adds the header or query parameter of `auth`, unless the request already
/// has one of that name.
fn apply_auth(
    auth: &Auth,
    url: &mut Url,
    headers: &mut Vec<Header>,
    fill: &impl Fn(&str) -> Result<String, UnresolvedVariable>,
) -> Result<(), AppError> {
    let (name, value) = match auth {
        // The OAuth 2 token is fetched, the signature or Digest answer
        // computed when sending.
        Auth::Inherit | Auth::None | Auth::OAuth2(_) | Auth::Digest { .. } | Auth::AwsSigV4(_) => {
            return Ok(());
        }
        Auth::Basic { username, password } => {
            let value = basic_credentials(&fill(username)?, &fill(password)?);
            (header::AUTHORIZATION.to_owned(), value)
        }
        Auth::Bearer { token } => (
            header::AUTHORIZATION.to_owned(),
            format!("{} {}", auth_scheme::BEARER, fill(token)?),
        ),
        Auth::ApiKey {
            name,
            value,
            placement: KeyPlacement::Query,
        } => {
            let name = fill(name)?.trim().to_owned();
            if !url.query_pairs().any(|(key, _)| key == name) {
                url.query_pairs_mut().append_pair(&name, &fill(value)?);
            }
            return Ok(());
        }
        Auth::ApiKey {
            name,
            value,
            placement: KeyPlacement::Header,
        } => (fill(name)?.trim().to_owned(), fill(value)?),
    };
    let present = headers
        .iter()
        .any(|header| header.name.eq_ignore_ascii_case(&name));
    if !present {
        headers.push(checked_header(&name, &value)?);
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/resolve.rs"]
mod tests;
