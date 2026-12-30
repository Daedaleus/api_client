//! Which variables the requests of a collection expect from the collection
//! or the chosen environment – to point out a missing value before a request
//! fails.

use std::collections::{BTreeMap, BTreeSet};

use crate::auth::Auth;
use crate::collection::{Body, Collection, Item, ItemId, Request};
use crate::dynamic::DynamicValue;
use crate::environment::{Variable, placeholder_names};
use crate::params::path_param_names;

/// The requests that need a variable, in tree order, by its name.
pub type VariableUses = BTreeMap<String, Vec<ItemId>>;

/// The variables the requests of `collection` use without a folder or the
/// request itself defining them.
///
/// Variables that a script of the collection or one of `more_scripts` (its
/// flows) sets are left out: they get their value while running.
#[must_use]
pub fn variable_uses(collection: &Collection, more_scripts: &[String]) -> VariableUses {
    let mut set_by_scripts = BTreeSet::new();
    for source in more_scripts {
        set_by_scripts.extend(names_set_by(source));
    }
    for source in [
        &collection.scripts.pre_request,
        &collection.scripts.post_response,
    ] {
        set_by_scripts.extend(names_set_by(source));
    }
    add_script_names(&collection.items, &mut set_by_scripts);

    let mut uses = VariableUses::new();
    add_uses(
        collection,
        &collection.items,
        &mut Vec::new(),
        &set_by_scripts,
        &mut uses,
    );
    uses
}

fn add_script_names<'a>(items: &'a [Item], names: &mut BTreeSet<&'a str>) {
    for item in items {
        let scripts = match item {
            Item::Folder(folder) => {
                add_script_names(&folder.items, names);
                &folder.scripts
            }
            Item::Request(request) => &request.scripts,
        };
        names.extend(names_set_by(&scripts.pre_request));
        names.extend(names_set_by(&scripts.post_response));
    }
}

fn add_uses<'a>(
    collection: &Collection,
    items: &'a [Item],
    around: &mut Vec<&'a [Variable]>,
    set_by_scripts: &BTreeSet<&str>,
    uses: &mut VariableUses,
) {
    for item in items {
        match item {
            Item::Folder(folder) => {
                around.push(&folder.variables);
                add_uses(collection, &folder.items, around, set_by_scripts, uses);
                around.pop();
            }
            Item::Request(request) => {
                let auth = collection.auth_for(request.id, &request.auth);
                let defined = |name: &str| {
                    around
                        .iter()
                        .copied()
                        .chain([request.variables.as_slice()])
                        .flatten()
                        .any(|variable| variable.enabled && variable.name.trim() == name)
                };
                let names: BTreeSet<&str> = texts(request, &auth)
                    .into_iter()
                    .flat_map(placeholder_names)
                    .filter(|name| {
                        !set_by_scripts.contains(name)
                            && !defined(name)
                            && DynamicValue::named(name).is_none()
                    })
                    .collect();
                for name in names {
                    uses.entry(name.to_owned()).or_default().push(request.id);
                }
            }
        }
    }
}

/// Every text of `request` in which placeholders are filled when sending.
fn texts<'a>(request: &'a Request, auth: &'a Auth) -> Vec<&'a str> {
    let mut texts = vec![request.url.as_str()];
    let in_url = path_param_names(&request.url);
    for param in &request.path_params {
        if in_url.contains(&param.name.as_str()) {
            texts.push(&param.value);
        }
    }
    for header in request.headers.iter().filter(|header| header.enabled) {
        texts.extend([header.name.as_str(), &header.value]);
    }
    match &request.body {
        Body::None => {}
        Body::Json(text) | Body::Text(text) | Body::Binary(text) => texts.push(text),
        Body::Form(fields) => {
            for field in fields.iter().filter(|field| field.enabled) {
                texts.extend([field.name.as_str(), &field.value]);
            }
        }
        Body::Multipart(fields) => {
            for field in fields.iter().filter(|field| field.enabled) {
                texts.extend([field.name.as_str(), &field.value]);
            }
        }
        Body::GraphQl(graphql) => {
            texts.extend([
                graphql.query.as_str(),
                &graphql.variables,
                &graphql.operation,
            ]);
        }
    }
    match auth {
        Auth::Inherit | Auth::None => {}
        Auth::Basic { username, password } | Auth::Digest { username, password } => {
            texts.extend([username.as_str(), password]);
        }
        Auth::Bearer { token } => texts.push(token),
        Auth::ApiKey { name, value, .. } => texts.extend([name.as_str(), value]),
        Auth::OAuth2(oauth) => texts.extend([
            oauth.token_url.as_str(),
            &oauth.auth_url,
            &oauth.redirect_url,
            &oauth.client_id,
            &oauth.client_secret,
            &oauth.scope,
            &oauth.username,
            &oauth.password,
        ]),
        Auth::AwsSigV4(aws) => texts.extend([
            aws.access_key_id.as_str(),
            &aws.secret_access_key,
            &aws.session_token,
            &aws.region,
            &aws.service,
        ]),
    }
    texts
}

/// The names a script sets as literals: `env.set('name', …)`, also in the
/// dialects of imported scripts (`pm.environment.set("name", …)`). Good
/// enough for a hint; the script is not run.
fn names_set_by(source: &str) -> impl Iterator<Item = &str> {
    const SET: &str = ".set(";
    source.match_indices(SET).filter_map(|(index, _)| {
        let argument = source[index + SET.len()..].trim_start();
        let quote = argument
            .chars()
            .next()
            .filter(|c| matches!(c, '\'' | '"' | '`'))?;
        let name = &argument[quote.len_utf8()..];
        name.find(quote).map(|end| &name[..end])
    })
}

#[cfg(test)]
#[path = "tests/usage.rs"]
mod tests;
