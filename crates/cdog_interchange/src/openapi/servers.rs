//! Servers of a description: the first is the `baseUrl` of the collection,
//! several become an environment each.

use std::collections::HashSet;

use cdog_domain::environment::{Environment, Variable};
use serde_json::Value;
use url::Url;

use super::BASE_URL;

/// Server for descriptions that name none.
const NO_SERVER: &str = "http://localhost";
/// Longer descriptions of a server are explanations, not names.
const MAX_NAME: usize = 40;

/// The address of a server.
pub(super) struct Server {
    /// Absolute, without a slash at the end.
    pub url: String,
    /// As written, if its host is not known.
    pub relative: Option<String>,
}

/// The servers of a description, operation or path.
pub(super) fn listed(value: &Value) -> impl Iterator<Item = &Value> {
    value
        .get("servers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// The first server of a description. Without one it is the root of where
/// the description is.
pub(super) fn first(root: &Value, origin: Option<&Url>) -> Server {
    listed(root).next().map_or_else(
        || {
            let url = origin.and_then(|origin| origin.join("/").ok());
            let url = url.map_or_else(|| NO_SERVER.to_owned(), String::from);
            Server {
                url: url.trim_end_matches('/').to_owned(),
                relative: None,
            }
        },
        |server| address(server, origin),
    )
}

/// The address of `server` with the defaults of its variables.
pub(super) fn address(server: &Value, origin: Option<&Url>) -> Server {
    let mut url = server
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or(NO_SERVER)
        .to_owned();
    for (name, variable) in server
        .get("variables")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if let Some(default) = variable.get("default").and_then(Value::as_str) {
            url = url.replace(&format!("{{{name}}}"), default);
        }
    }
    let absolute = |url: &str| Server {
        url: url.trim_end_matches('/').to_owned(),
        relative: None,
    };
    if url.contains("://") {
        return absolute(&url);
    }
    if let Some(resolved) = origin.and_then(|origin| origin.join(&url).ok()) {
        return absolute(resolved.as_str());
    }
    let written = url.trim_end_matches('/');
    Server {
        url: format!("{NO_SERVER}/{}", written.trim_start_matches('/'))
            .trim_end_matches('/')
            .to_owned(),
        relative: Some(written.to_owned()),
    }
}

/// An environment with its own `baseUrl` per server; none if there is only
/// one to choose from.
pub(super) fn environments(root: &Value, origin: Option<&Url>) -> Vec<Environment> {
    let mut urls = HashSet::new();
    let mut names = HashSet::new();
    let environments: Vec<Environment> = listed(root)
        .filter_map(|server| {
            let url = address(server, origin).url;
            if !urls.insert(url.clone()) {
                return None;
            }
            let wanted = name(server, &url);
            let mut name = wanted.clone();
            let mut number = 2;
            // File names do not tell upper and lower case apart.
            while !names.insert(name.to_lowercase()) {
                name = format!("{wanted} {number}");
                number += 1;
            }
            Some(Environment {
                variables: vec![Variable::plain(BASE_URL, url)],
                ..Environment::new(name)
            })
        })
        .collect();
    if environments.len() > 1 {
        environments
    } else {
        Vec::new()
    }
}

/// What the description calls the server, else its host.
fn name(server: &Value, url: &str) -> String {
    let described = server
        .get("description")
        .and_then(Value::as_str)
        .and_then(|text| text.trim().lines().next())
        .map(|line| line.trim().trim_end_matches('.'))
        .filter(|line| !line.is_empty() && line.chars().count() <= MAX_NAME);
    described.map_or_else(
        || {
            let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
            rest.split('/').next().unwrap_or(rest).to_owned()
        },
        str::to_owned,
    )
}

#[cfg(test)]
#[path = "../tests/openapi_servers.rs"]
mod tests;
