//! Insomnia's export format 5 (YAML, Insomnia 11 and later).
//!
//! Format 5 nests folders and requests and groups some of their fields
//! (`meta`, `scripts`, `settings`), but describes the same things as
//! format 4. So it is rewritten as format 4's flat list of resources and
//! converted from there; there is one place that knows what an Insomnia
//! request means.

use serde_json::{Map, Value, json};

use super::{EXPORT, kind};

/// End of the `type` of every format 5 file, before the version.
const MARK: &str = ".insomnia.rest/5";
/// Starts of `type` for files that hold requests.
const WITH_REQUESTS: [&str; 2] = ["collection", "spec"];
/// Id of the workspace in the rewritten list.
const WORKSPACE_ID: &str = "workspace";

/// Starts of `meta.id` that tell the kinds of requests apart.
const ID_PREFIXES: [(&str, &str); 3] = [
    ("greq", kind::GRPC),
    ("ws-req", kind::WEBSOCKET),
    ("socketio-req", kind::SOCKET_IO),
];

/// What a file of format 5 is.
pub(crate) enum Format5 {
    /// Requests, as a format 4 export.
    Requests(Value),
    /// Something without requests, e.g. `mock` or `environment`.
    Other(String),
}

/// Reads `root` as format 5; `None` if it is something else.
pub(crate) fn read(root: &Value) -> Option<Format5> {
    let kind = root.get("type")?.as_str()?;
    let (kind, _) = kind.split_once(MARK)?;
    if !WITH_REQUESTS.contains(&kind) {
        return Some(Format5::Other(kind.to_owned()));
    }
    let mut resources = Vec::new();
    resources.push(Value::Object(flat(
        root,
        kind::WORKSPACE,
        WORKSPACE_ID,
        "",
        0,
    )));
    if let Some(base) = root.get("environments") {
        environments(base, &mut resources);
    }
    children(root.get("collection"), WORKSPACE_ID, &mut resources);
    Some(Format5::Requests(
        json!({ "_type": EXPORT, "resources": resources }),
    ))
}

fn environments(base: &Value, resources: &mut Vec<Value>) {
    const BASE_ID: &str = "environment";
    resources.push(Value::Object(flat(
        base,
        kind::ENVIRONMENT,
        BASE_ID,
        WORKSPACE_ID,
        0,
    )));
    for (index, environment) in list(base.get("subEnvironments")).enumerate() {
        let id = format!("{BASE_ID}-{index}");
        resources.push(Value::Object(flat(
            environment,
            kind::ENVIRONMENT,
            &id,
            BASE_ID,
            index,
        )));
    }
}

/// Folders and requests with everything below them.
fn children(items: Option<&Value>, parent: &str, resources: &mut Vec<Value>) {
    for (index, item) in list(items).enumerate() {
        let id = format!("{parent}/{index}");
        let kind = kind_of(item);
        resources.push(Value::Object(flat(item, kind, &id, parent, index)));
        if kind == kind::GROUP {
            children(item.get("children"), &id, resources);
        }
    }
}

fn kind_of(item: &Value) -> &'static str {
    if item.get("children").is_some() {
        return kind::GROUP;
    }
    let id = item
        .pointer("/meta/id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if let Some((_, kind)) = ID_PREFIXES
        .iter()
        .find(|(prefix, _)| id.starts_with(prefix))
    {
        return kind;
    }
    // Files written by hand or by other tools may have no ids.
    let has = |key: &str| item.get(key).is_some();
    if has("protoMethodName") || has("protoFileId") {
        kind::GRPC
    } else if has("eventListeners") {
        kind::SOCKET_IO
    } else if has("method") || !is_socket_url(item) {
        kind::REQUEST
    } else {
        kind::WEBSOCKET
    }
}

fn is_socket_url(item: &Value) -> bool {
    item.get("url")
        .and_then(Value::as_str)
        .is_some_and(|url| url.starts_with("ws://") || url.starts_with("wss://"))
}

/// `item` with format 4's names for what format 5 groups.
fn flat(item: &Value, kind: &str, id: &str, parent: &str, index: usize) -> Map<String, Value> {
    let mut resource = item.as_object().cloned().unwrap_or_default();
    for nested in [
        "children",
        "collection",
        "environments",
        "subEnvironments",
        "spec",
    ] {
        resource.remove(nested);
    }
    resource.insert("_type".into(), kind.into());
    resource.insert("_id".into(), id.into());
    resource.insert("parentId".into(), parent.into());
    // Without a sort key the place in the file counts.
    resource.insert("metaSortKey".into(), index.into());
    for (from, to) in [
        ("/meta/sortKey", "metaSortKey"),
        ("/meta/description", "description"),
        ("/scripts/preRequest", "preRequestScript"),
        ("/scripts/afterResponse", "afterResponseScript"),
        ("/settings/followRedirects", "settingFollowRedirects"),
        ("/settings/cookies/send", "settingSendCookies"),
        ("/settings/cookies/store", "settingStoreCookies"),
    ] {
        if let Some(value) = item.pointer(from) {
            resource.insert(to.to_owned(), value.clone());
        }
    }
    resource
}

fn list(items: Option<&Value>) -> impl Iterator<Item = &Value> {
    items.and_then(Value::as_array).into_iter().flatten()
}

#[cfg(test)]
#[path = "../tests/insomnia_v5.rs"]
mod tests;
