//! Auth where it is easiest to change: descriptions often name the same
//! security scheme at every operation, or only declare it. As auth of the
//! collection or a folder it is set once and inherited by the requests.
//! What each operation needs stays the same.

use ac_domain::auth::Auth;
use ac_domain::collection::Item;

/// Moves the auth most operations name to the collection (if `collection`
/// has none, i.e. the description has no `security` of its own), and auth
/// all requests of a folder share to that folder. `declared` is used if no
/// operation says anything about security.
pub(super) fn share(collection: &mut Auth, items: &mut [Item], declared: Option<Auth>) {
    if *collection == Auth::Inherit {
        let mut own: Vec<&mut Auth> = Vec::new();
        request_auths(items, &mut own);
        if own.iter().all(|auth| **auth == Auth::Inherit) {
            *collection = declared.unwrap_or(Auth::Inherit);
        } else if let Some(common) = most_common(&own) {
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

/// The auth at least half of the requests name (the first of equals).
fn most_common(own: &[&mut Auth]) -> Option<Auth> {
    let count = |auth: &Auth| own.iter().filter(|other| ***other == *auth).count();
    own.iter()
        .map(|auth| &**auth)
        .filter(|auth| is_login(auth))
        .rev()
        .max_by_key(|auth| count(auth))
        .filter(|auth| count(auth) * 2 >= own.len())
        .cloned()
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
