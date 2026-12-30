//! One operation of a description as a request: name, URL with variables,
//! headers, body, auth, docs and examples.

use cdog_domain::auth::Auth;
use cdog_domain::collection::Request;
use cdog_domain::protocol::{HttpMethod, header};
use serde_json::Value;
use url::Url;

use super::schema::Document;
use super::security::Security;
use super::{BASE_URL, body, details, parameters, responses, servers};
use crate::import::{Skipped, SkippedKind};

/// An operation and where it is.
pub(super) struct Operation<'a> {
    /// Lower case, as in the description.
    pub method: &'a str,
    /// The path with `{parameters}`.
    pub path: &'a str,
    /// The item with parameters shared by its operations.
    pub path_item: &'a Value,
    /// The operation itself.
    pub spec: &'a Value,
}

/// What applies to all operations.
pub(super) struct Shared<'a> {
    pub document: &'a Document<'a>,
    pub security: &'a Security<'a>,
    /// The auth of the collection.
    pub auth: &'a Auth,
    /// The value of the variable `baseUrl`.
    pub base_url: &'a str,
    /// Where the description was downloaded from.
    pub origin: Option<&'a Url>,
    /// The `security` of operations without their own.
    pub needed: Option<&'a Value>,
}

/// The operation as a request.
pub(super) fn operation(
    shared: &Shared<'_>,
    operation: &Operation<'_>,
    skipped: &mut Vec<Skipped>,
) -> Request {
    let document = shared.document;
    let op = operation.spec;
    let name = op
        .get("summary")
        .or_else(|| op.get("operationId"))
        .and_then(Value::as_str)
        .map_or_else(
            || format!("{} {}", operation.method.to_uppercase(), operation.path),
            str::to_owned,
        );
    let mut request = Request::new(name);
    request.method = operation
        .method
        .to_uppercase()
        .parse()
        .unwrap_or(HttpMethod::Get);
    let server = server(shared, operation, &request.name, skipped);
    request.url = format!("{server}{}", path_with_variables(operation.path));
    let parameters = parameters::of(document, operation.path_item, op);
    parameters::add(document, &parameters, &mut request);

    let needed = op.get("security").or(shared.needed);
    for key in shared.security.further(needed, &request.name, skipped) {
        parameters::add_key(key, &mut request);
    }

    let body = op.get("requestBody").map(|body| document.resolve(body));
    if let Some(body) = body {
        let (content, content_type) = body::of(document, body, &request.name, skipped);
        request.body = content;
        let given = request
            .headers
            .iter()
            .any(|header| header.name.eq_ignore_ascii_case(header::CONTENT_TYPE));
        request.headers.extend(content_type.filter(|_| !given));
    }
    // The summary names the request; the rest documents it.
    request.docs = details::docs(document, op, &parameters, body);
    request.examples = responses::examples(document, op);
    if let Some(auth) = shared
        .security
        .auth(op.get("security"), &request.name, skipped)
        && auth != *shared.auth
    {
        request.auth = auth;
    }
    request
}

/// `{{baseUrl}}`, or the address of the server the operation or its path has
/// for itself.
fn server(
    shared: &Shared<'_>,
    operation: &Operation<'_>,
    item: &str,
    skipped: &mut Vec<Skipped>,
) -> String {
    let own = [operation.spec, operation.path_item]
        .into_iter()
        .find_map(|place| servers::listed(place).next())
        .map(|server| servers::address(server, shared.origin))
        .filter(|server| server.url != shared.base_url);
    let Some(own) = own else {
        return format!("{{{{{BASE_URL}}}}}");
    };
    if let Some(url) = own.relative {
        skipped.push(super::skipped(item, SkippedKind::RelativeServer(url)));
    }
    own.url
}

/// `/pets/{petId}` as `/pets/{{petId}}`.
fn path_with_variables(path: &str) -> String {
    path.replace('{', "{{").replace('}', "}}")
}
