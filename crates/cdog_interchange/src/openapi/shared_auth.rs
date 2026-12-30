//! Auth where it is easiest to change: descriptions often name the same
//! security scheme at every operation, or only declare it. As auth of the
//! collection or a folder it is set once and inherited by the requests.
//! What each operation needs stays the same.

use cdog_domain::auth::{Auth, OAuth2};
use cdog_domain::collection::Item;

/// Whether neither the collection nor a request says anything about auth.
pub(super) fn is_undecided(collection: &Auth, items: &mut [Item]) -> bool {
    let mut own = Vec::new();
    request_auths(items, &mut own);
    *collection == Auth::Inherit && own.iter().all(|auth| **auth == Auth::Inherit)
}

/// Moves the auth most operations name to the collection (if `collection`
/// has none, i.e. the description has no `security` of its own), and auth
/// all requests of a folder share to that folder.
pub(super) fn share(collection: &mut Auth, items: &mut [Item]) {
    if *collection == Auth::Inherit {
        let mut own: Vec<&mut Auth> = Vec::new();
        request_auths(items, &mut own);
        if let Some(common) = most_common(&own) {
            for auth in own {
                if *auth == common {
                    *auth = Auth::Inherit;
                } else if *auth == Auth::Inherit {
                    // Without `security` an operation is open to everyone.
                    *auth = Auth::None;
                }
            }
            *collection = common;
        }
    }
    for item in items {
        if let Item::Folder(folder) = item {
            let mut own = Vec::new();
            request_auths(&mut folder.items, &mut own);
            let first = own.first().map(|auth| (**auth).clone());
            if let Some(shared) = first.filter(is_login)
                && own.iter().all(|auth| **auth == shared)
            {
                for auth in own {
                    *auth = Auth::Inherit;
                }
                folder.auth = shared;
            }
        }
    }
}

/// The auth most requests name (the first of equals), if at least half of
/// them sign in the same way: requests that need other scopes of the same
/// `OAuth` 2 count too.
fn most_common(own: &[&mut Auth]) -> Option<Auth> {
    let count = |matches: &dyn Fn(&Auth) -> bool| own.iter().filter(|auth| matches(auth)).count();
    own.iter()
        .map(|auth| &**auth)
        .filter(|auth| is_login(auth))
        .filter(|auth| count(&|other| same_login(auth, other)) * 2 >= own.len())
        .rev()
        .max_by_key(|auth| count(&|other| other == *auth))
        .cloned()
}

/// Whether both are the same but for the scopes.
fn same_login(one: &Auth, other: &Auth) -> bool {
    match (one, other) {
        (Auth::OAuth2(one), Auth::OAuth2(other)) => {
            let other = OAuth2 {
                scope: one.scope.clone(),
                ..other.clone()
            };
            *one == other
        }
        _ => one == other,
    }
}

/// Real auth, not "as around it" or "none".
fn is_login(auth: &Auth) -> bool {
    !matches!(auth, Auth::Inherit | Auth::None)
}

fn request_auths<'a>(items: &'a mut [Item], auths: &mut Vec<&'a mut Auth>) {
    for item in items {
        match item {
            Item::Request(request) => auths.push(&mut request.auth),
            Item::Folder(folder) => request_auths(&mut folder.items, auths),
        }
    }
}

#[cfg(test)]
#[path = "../tests/openapi_shared_auth.rs"]
mod tests;
