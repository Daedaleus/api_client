//! Display texts as translation keys with arguments.
//!
//! The application layer never produces translated text: it hands out a key
//! and named arguments, the UI looks the key up in `locales/app.json`. So a
//! language switch also changes messages that are already on screen.

use std::collections::BTreeMap;

use serde::Serialize;

/// A display text: translation key plus named arguments for its placeholders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct UserText {
    /// Key in `locales/app.json`, e.g. `error.connect`.
    pub key: &'static str,
    /// Values for the `{name}` placeholders of the text.
    pub args: BTreeMap<&'static str, String>,
}

impl UserText {
    /// A text without arguments.
    #[must_use]
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            args: BTreeMap::new(),
        }
    }

    /// Adds the value for placeholder `{name}`.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.args.insert(name, value.into());
        self
    }
}

/// Every translation key the application layer uses.
pub mod keys {
    /// The URL field is empty.
    pub const URL_EMPTY: &str = "error.url_empty";
    /// The URL cannot be parsed. Argument: `reason`.
    pub const URL_INVALID: &str = "error.url_invalid";
    /// The URL scheme does not work here. Argument: `scheme`.
    pub const URL_SCHEME: &str = "error.url_scheme";
    /// The method is not a valid token. Argument: `method`.
    pub const METHOD_INVALID: &str = "error.method_invalid";
    /// A header cannot be sent. Argument: `name`.
    pub const HEADER_INVALID: &str = "error.header_invalid";
    /// A `{{name}}` has no value. Argument: `name`.
    pub const VARIABLE_UNKNOWN: &str = "error.variable_unknown";
    /// A secret variable is used, but none of the user's keys can decrypt
    /// it. Argument: `name`.
    pub const SECRET_UNAVAILABLE: &str = "error.secret_unavailable";
    /// Recipients not changed: an environment's secrets cannot be decrypted.
    /// Argument: `environment`.
    pub const SECRET_NOT_REENCRYPTED: &str = "error.secret_not_reencrypted";
    /// The secrets of the collection itself cannot be re-encrypted.
    pub const SECRET_COLLECTION_NOT_REENCRYPTED: &str = "error.secret_collection_not_reencrypted";
    /// None of the user's keys can decrypt the secrets.
    pub const SECRET_NO_KEY: &str = "error.secret_no_key";
    /// Nobody to encrypt the secrets for.
    pub const SECRET_NO_RECIPIENTS: &str = "error.secret_no_recipients";
    /// A line of `.age-recipients` is no public key. Argument: `recipient`.
    pub const SECRET_INVALID_RECIPIENT: &str = "error.secret_invalid_recipient";
    /// The encrypted secrets are damaged. Argument: `detail`.
    pub const SECRET_DAMAGED: &str = "error.secret_damaged";
    /// The user's own key cannot be read or created. Argument: `detail`.
    pub const SECRET_KEY: &str = "error.secret_key";
    /// Adding a key: it is no private key.
    pub const KEY_NOT_PRIVATE: &str = "error.key_not_private";
    /// Adding a key: it is the public half.
    pub const KEY_PUBLIC_ONLY: &str = "error.key_public_only";
    /// Adding a key: this kind cannot be used.
    pub const KEY_UNSUPPORTED: &str = "error.key_unsupported";
    /// Adding a key: it is protected.
    pub const KEY_PASSPHRASE_NEEDED: &str = "error.key_passphrase_needed";
    /// Adding a key: the passphrase does not fit.
    pub const KEY_PASSPHRASE_WRONG: &str = "error.key_passphrase_wrong";
    /// Changing a key that is not there.
    pub const KEY_UNKNOWN: &str = "error.key_unknown";
    /// No answer in time.
    pub const TIMEOUT: &str = "error.timeout";
    /// No connection. Argument: `detail`.
    pub const CONNECT: &str = "error.connect";
    /// A file of the body cannot be read. Arguments: `path`, `detail`.
    pub const FILE_UNREADABLE: &str = "error.file_unreadable";
    /// A relative file path in a request that belongs to no collection.
    /// Argument: `path`.
    pub const FILE_RELATIVE: &str = "error.file_relative";
    /// Digest authentication chosen for a WebSocket.
    pub const SOCKET_DIGEST: &str = "error.socket_digest";
    /// A message that is no text.
    pub const SOCKET_MESSAGE_KIND: &str = "error.socket_message_kind";
    /// A message for a closed connection.
    pub const SOCKET_NOT_OPEN: &str = "error.socket_not_open";
    /// The server did not open the WebSocket (`status`).
    pub const SOCKET_REFUSED: &str = "error.socket_refused";
    /// Digest or AWS authentication chosen for gRPC.
    pub const GRPC_AUTH: &str = "error.grpc_auth";
    /// No usable schema for a gRPC method (`detail`).
    pub const GRPC_SCHEMA: &str = "error.grpc_schema";
    /// The answer is no gRPC (`detail`).
    pub const GRPC_PROTOCOL: &str = "error.grpc_protocol";
    /// The body is no message of the gRPC method (`detail`).
    pub const GRPC_MESSAGE: &str = "error.grpc_message";
    /// GraphQL variables that are no JSON object (`detail`).
    pub const GRAPHQL_VARIABLES: &str = "error.graphql_variables";
    /// A pasted text is no usable cURL command. Argument: `detail`.
    pub const CURL_INVALID: &str = "error.curl_invalid";
    /// A pasted `SignalR` message is neither hex nor Base64 nor JSON.
    pub const SIGNALR_ENCODING: &str = "error.signalr_encoding";
    /// Pasted bytes are no `SignalR` messages.
    pub const SIGNALR_NO_MESSAGES: &str = "error.signalr_no_messages";
    /// A file cannot be imported. Argument: `detail`.
    pub const IMPORT_INVALID: &str = "error.import_invalid";
    /// An import left out a declarative assertion. Arguments: `item`, `assertion`.
    pub const IMPORT_SKIPPED_ASSERTION: &str = "import.skipped_assertion";
    /// An import left out an auth type. Arguments: `item`, `kind`.
    pub const IMPORT_SKIPPED_AUTH: &str = "import.skipped_auth";
    /// An import left out headers of a folder or the collection. Argument:
    /// `item`.
    pub const IMPORT_SKIPPED_HEADERS: &str = "import.skipped_headers";
    /// An import left out a body. Arguments: `item`, `mode`.
    pub const IMPORT_SKIPPED_BODY: &str = "import.skipped_body";
    /// An export left out a secret value. Arguments: `item`, `name`.
    pub const EXPORT_SECRET_VALUE: &str = "export.secret_value";
    /// An export has no place for a time limit. Argument: `item`.
    pub const EXPORT_TIMEOUT: &str = "export.timeout";
    /// An export has no place for the redirect setting. Argument: `item`.
    pub const EXPORT_REDIRECTS: &str = "export.redirects";
    /// An export has no place for the certificate check. Argument: `item`.
    pub const EXPORT_CERTIFICATE_CHECK: &str = "export.certificate_check";
    /// An export leaves out a flow. Argument: `item`.
    pub const EXPORT_FLOW: &str = "export.flow";
    /// An export has no place for the cookie setting. Argument: `item`.
    pub const EXPORT_COOKIES: &str = "export.cookies";
    /// An export reads a secret from an environment variable. Arguments:
    /// `item`, `name`, `variable`.
    pub const EXPORT_SECRET_FROM_ENVIRONMENT: &str = "export.secret_from_environment";
    /// An export kept a script for another tool only as a comment.
    /// Argument: `item`.
    pub const EXPORT_FOREIGN_SCRIPT: &str = "export.foreign_script";
    /// A file that goes along with an export exists and was kept.
    /// Argument: `item` (the file).
    pub const EXPORT_KEPT_FILE: &str = "export.kept_file";
    /// Recorded entries that are no API calls (HAR). Arguments: `item`,
    /// `kind`, `count`.
    pub const IMPORT_SKIPPED_RESOURCES: &str = "import.skipped_resources";
    /// An import left out a request kind (gRPC …). Arguments: `item`, `kind`.
    pub const IMPORT_SKIPPED_REQUEST_KIND: &str = "import.skipped_request_kind";
    /// A template tag stayed as text (Insomnia). Arguments: `item`, `tag`.
    pub const IMPORT_TEMPLATE_TAG: &str = "import.template_tag";
    /// A relative `OpenAPI` server. Placeholders: `item`, `url`.
    pub const IMPORT_RELATIVE_SERVER: &str = "import.relative_server";
    /// Import: parts of a description are in another file.
    pub const IMPORT_OTHER_FILE: &str = "import.other_file";
    /// A `SignalR` hub does not let the app connect.
    pub const HUB_REFUSED: &str = "error.hub_refused";
    /// A message to a `SignalR` hub that is none.
    pub const HUB_MESSAGE: &str = "error.hub_message";
    /// Import: a request needs a second login at the same time.
    pub const IMPORT_FURTHER_LOGIN: &str = "import.further_login";
    /// Import: webhooks and callbacks, which the server sends.
    pub const IMPORT_SERVER_CALLS: &str = "import.server_calls";
    /// An `OpenAPI` token URL that was guessed. Placeholders: `item`, `url`.
    pub const IMPORT_TOKEN_URL: &str = "import.token_url";
    /// `OAuth` 2 without a token URL. Placeholder: `item`.
    pub const IMPORT_NO_TOKEN_URL: &str = "import.no_token_url";
    /// `OpenID` Connect: where its URLs are. Placeholders: `item`, `url`.
    pub const IMPORT_OPENID: &str = "import.openid";
    // What an update of a collection did. Argument: `item`.
    /// An import from a URL got nothing usable. Placeholder: `detail`.
    pub const IMPORT_DOWNLOAD: &str = "error.import_download";
    /// An import from a URL needs a login. The UI asks for one and tries
    /// again. Placeholder: `host`.
    pub const IMPORT_LOGIN: &str = "error.import_login";
    /// Any other transport failure. Argument: `detail`.
    pub const REQUEST: &str = "error.request";
    /// No OAuth 2 access token. Placeholder: `detail`.
    pub const OAUTH_TOKEN: &str = "error.oauth_token";
    /// A web page of the app cannot be opened. Arguments: `detail`.
    pub const OPEN_PAGE: &str = "error.open_page";
    /// Nobody signed in in the browser in time.
    pub const OAUTH_SIGN_IN_TIMEOUT: &str = "error.oauth_sign_in_timeout";
    /// Redirect URL not on the loopback address. Placeholder: `url`.
    pub const OAUTH_REDIRECT: &str = "error.oauth_redirect";
    /// The pre-request script failed. Placeholder: `detail`.
    pub const SCRIPT_PRE_REQUEST: &str = "error.script_pre_request";
    /// The post-response script failed. Placeholder: `detail`.
    pub const SCRIPT_POST_RESPONSE: &str = "error.script_post_response";
    /// The pre-request script of a folder or the collection failed.
    /// Placeholders: `owner`, `detail`.
    pub const SCRIPT_PRE_REQUEST_OF: &str = "error.script_pre_request_of";
    /// The post-response script of a folder or the collection failed.
    /// Placeholders: `owner`, `detail`.
    pub const SCRIPT_POST_RESPONSE_OF: &str = "error.script_post_response_of";
    /// Checking or completing a script failed. Placeholder: `detail`.
    pub const SCRIPT_ASSIST: &str = "error.script_assist";
    /// The request history cannot be read or written. Placeholder: `detail`.
    pub const HISTORY: &str = "error.history";
    /// Cookies cannot be read or kept. Placeholder: `detail`.
    pub const COOKIES: &str = "error.cookies";
    /// The app's settings cannot be read, written or applied. Placeholder:
    /// `detail`.
    pub const SETTINGS: &str = "error.settings";

    /// A file or folder cannot be read or written. Arguments: `path`, `detail`.
    pub const STORE_IO: &str = "error.store_io";
    /// A file is damaged. Arguments: `path`, `detail`.
    pub const STORE_DAMAGED: &str = "error.store_damaged";
    /// A file comes from a newer version and is not written. Argument: `path`.
    pub const STORE_READ_ONLY: &str = "error.store_read_only";
    /// The folder is no collection. Argument: `path`.
    pub const NOT_A_COLLECTION: &str = "error.not_a_collection";
    /// A collection already exists there. Argument: `path`.
    pub const COLLECTION_EXISTS: &str = "error.collection_exists";
    /// The folder is no project. Argument: `path`.
    pub const NOT_A_PROJECT: &str = "error.not_a_project";
    /// A project already exists there. Argument: `path`.
    pub const PROJECT_EXISTS: &str = "error.project_exists";
    /// The collection is on another drive than the project. Argument: `path`.
    pub const OTHER_DRIVE: &str = "error.other_drive";
    /// No environment of this name. Argument: `name`.
    pub const UNKNOWN_ENVIRONMENT: &str = "error.unknown_environment";
    /// Several environments have this name. Arguments: `name`, `paths`.
    pub const AMBIGUOUS_ENVIRONMENT: &str = "error.ambiguous_environment";
    /// An environment cannot belong to itself or to a missing one.
    pub const ENVIRONMENT_CYCLE: &str = "error.environment_cycle";
    /// Others belong to the environment to delete. Argument: `name`.
    pub const ENVIRONMENT_IN_USE: &str = "error.environment_in_use";
    /// Nothing matches what should be run. Argument: `path`.
    pub const NOTHING_TO_RUN: &str = "error.nothing_to_run";
    /// No expected statuses to check.
    pub const NOTHING_EXPECTED: &str = "error.nothing_expected";
    /// The request to send first with every role is gone.
    pub const ACCESS_BEFORE_GONE: &str = "error.access_before_gone";
    /// No values to try, or too many.
    pub const VALUES_TO_TRY: &str = "error.values_to_try";
    /// The place for tried values is gone.
    pub const TRY_PLACE_GONE: &str = "error.try_place_gone";
    /// The collection has no flows.
    pub const NO_FLOWS: &str = "error.no_flows";
    /// No flow of this name. Argument: `name`.
    pub const UNKNOWN_FLOW: &str = "error.unknown_flow";
    /// A flow broke off. Argument: `detail`.
    pub const FLOW: &str = "error.flow";
    /// A data file of a run cannot be read. Argument: `detail`.
    pub const DATA_FILE_INVALID: &str = "error.data_file_invalid";
    /// A data file that is neither CSV nor JSON. Argument: `path`.
    pub const DATA_FILE_FORMAT: &str = "error.data_file_format";
    /// The collection is not open (any more).
    pub const UNKNOWN_COLLECTION: &str = "error.unknown_collection";
    /// "Save as" for a saved collection.
    pub const ALREADY_SAVED: &str = "error.already_saved";
    /// No update was checked that could be carried out.
    pub const NO_UPDATE: &str = "error.no_update";
    /// The item does not exist (any more), e.g. changed outside the app.
    pub const UNKNOWN_ITEM: &str = "error.unknown_item";
    /// New items can only be created in the collection or a folder.
    pub const NOT_A_FOLDER: &str = "error.not_a_folder";
    /// A folder cannot go into itself or one of its folders.
    pub const MOVE_INTO_ITSELF: &str = "error.move_into_itself";
    /// Names must not be empty.
    pub const NAME_EMPTY: &str = "error.name_empty";
    /// A response to save is no longer kept.
    pub const RESPONSE_GONE: &str = "error.response_gone";
    /// A response with a binary body cannot become an example.
    pub const EXAMPLE_NOT_TEXT: &str = "error.example_not_text";
    /// A cookie name is empty or has spaces, `;` or `=`.
    pub const COOKIE_NAME: &str = "error.cookie_name";
    /// A cookie value has `;` or control characters.
    pub const COOKIE_VALUE: &str = "error.cookie_value";
    /// A cookie domain is empty or has spaces or `/`.
    pub const COOKIE_DOMAIN: &str = "error.cookie_domain";
    /// A cookie path does not start with `/`.
    pub const COOKIE_PATH: &str = "error.cookie_path";

    /// Comparing with the description: this status is not documented. Argument: `status`.
    pub const SCHEMA_STATUS: &str = "schema.undocumented_status";
    /// Comparing with the description: a documented body is missing.
    pub const SCHEMA_NO_BODY: &str = "schema.no_body";
    /// Comparing with the description: the body is not JSON.
    pub const SCHEMA_NOT_JSON: &str = "schema.not_json";
    /// Comparing with the description: a required field is missing.
    pub const SCHEMA_MISSING: &str = "schema.missing";
    /// Comparing with the description: a value has another type. Arguments: `expected`, `found`.
    pub const SCHEMA_TYPE: &str = "schema.wrong_type";
    /// Comparing with the description: a value is not in the list. Argument: `value`.
    pub const SCHEMA_NOT_ALLOWED: &str = "schema.not_allowed";
    /// Comparing with the description: a field the schema rules out.
    pub const SCHEMA_FORBIDDEN: &str = "schema.forbidden";
    /// `null` in an optional field.
    pub const SCHEMA_NULL: &str = "schema.null";
    /// Comparing with the description: a field nobody documented.
    pub const SCHEMA_UNDOCUMENTED: &str = "schema.undocumented";

    /// All keys with the names of their placeholders, checked against the
    /// translation file by a test.
    pub const ALL: [(&str, &[&str]); 119] = [
        (SCHEMA_STATUS, &["status"]),
        (SCHEMA_NO_BODY, &[]),
        (SCHEMA_NOT_JSON, &[]),
        (SCHEMA_MISSING, &[]),
        (SCHEMA_TYPE, &["expected", "found"]),
        (SCHEMA_NOT_ALLOWED, &["value"]),
        (SCHEMA_FORBIDDEN, &[]),
        (SCHEMA_NULL, &[]),
        (SCHEMA_UNDOCUMENTED, &[]),
        (URL_EMPTY, &[]),
        (SOCKET_DIGEST, &[]),
        (SOCKET_MESSAGE_KIND, &[]),
        (HUB_REFUSED, &["detail"]),
        (HUB_MESSAGE, &["example"]),
        (SOCKET_NOT_OPEN, &[]),
        (SOCKET_REFUSED, &["status"]),
        (GRPC_AUTH, &[]),
        (GRPC_SCHEMA, &["detail"]),
        (GRPC_PROTOCOL, &["detail"]),
        (GRPC_MESSAGE, &["detail"]),
        (GRAPHQL_VARIABLES, &["detail"]),
        (URL_INVALID, &["reason"]),
        (URL_SCHEME, &["scheme"]),
        (METHOD_INVALID, &["method"]),
        (HEADER_INVALID, &["name"]),
        (VARIABLE_UNKNOWN, &["name"]),
        (SECRET_UNAVAILABLE, &["name"]),
        (SECRET_NOT_REENCRYPTED, &["environment"]),
        (SECRET_COLLECTION_NOT_REENCRYPTED, &[]),
        (SECRET_NO_KEY, &[]),
        (SECRET_NO_RECIPIENTS, &[]),
        (SECRET_INVALID_RECIPIENT, &["recipient"]),
        (SECRET_DAMAGED, &["detail"]),
        (SECRET_KEY, &["detail"]),
        (KEY_NOT_PRIVATE, &[]),
        (KEY_PUBLIC_ONLY, &[]),
        (KEY_UNSUPPORTED, &["detail"]),
        (KEY_PASSPHRASE_NEEDED, &[]),
        (KEY_PASSPHRASE_WRONG, &[]),
        (KEY_UNKNOWN, &[]),
        (TIMEOUT, &[]),
        (CONNECT, &["detail"]),
        (FILE_UNREADABLE, &["path", "detail"]),
        (FILE_RELATIVE, &["path"]),
        (CURL_INVALID, &["detail"]),
        (SIGNALR_ENCODING, &[]),
        (SIGNALR_NO_MESSAGES, &[]),
        (IMPORT_INVALID, &["detail"]),
        (IMPORT_SKIPPED_ASSERTION, &["item", "assertion"]),
        (IMPORT_SKIPPED_AUTH, &["item", "kind"]),
        (IMPORT_SKIPPED_BODY, &["item", "mode"]),
        (IMPORT_RELATIVE_SERVER, &["item", "url"]),
        (IMPORT_OTHER_FILE, &["item", "file"]),
        (IMPORT_FURTHER_LOGIN, &["item", "name"]),
        (IMPORT_SERVER_CALLS, &["item", "count"]),
        (IMPORT_TOKEN_URL, &["item", "url"]),
        (IMPORT_NO_TOKEN_URL, &["item"]),
        (IMPORT_OPENID, &["item", "url"]),
        (EXPORT_SECRET_VALUE, &["item", "name"]),
        (EXPORT_TIMEOUT, &["item"]),
        (EXPORT_REDIRECTS, &["item"]),
        (EXPORT_CERTIFICATE_CHECK, &["item"]),
        (EXPORT_FLOW, &["item"]),
        (EXPORT_COOKIES, &["item"]),
        (
            EXPORT_SECRET_FROM_ENVIRONMENT,
            &["item", "name", "variable"],
        ),
        (EXPORT_FOREIGN_SCRIPT, &["item"]),
        (EXPORT_KEPT_FILE, &["item"]),
        (IMPORT_SKIPPED_RESOURCES, &["item", "kind", "count"]),
        (IMPORT_SKIPPED_REQUEST_KIND, &["item", "kind"]),
        (IMPORT_TEMPLATE_TAG, &["item", "tag"]),
        (IMPORT_DOWNLOAD, &["detail"]),
        (IMPORT_SKIPPED_HEADERS, &["item"]),
        (REQUEST, &["detail"]),
        (OAUTH_TOKEN, &["detail"]),
        (OAUTH_SIGN_IN_TIMEOUT, &[]),
        (OAUTH_REDIRECT, &["url"]),
        (SCRIPT_PRE_REQUEST, &["detail"]),
        (SCRIPT_POST_RESPONSE, &["detail"]),
        (SCRIPT_PRE_REQUEST_OF, &["owner", "detail"]),
        (SCRIPT_POST_RESPONSE_OF, &["owner", "detail"]),
        (SCRIPT_ASSIST, &["detail"]),
        (HISTORY, &["detail"]),
        (COOKIES, &["detail"]),
        (SETTINGS, &["detail"]),
        (STORE_IO, &["path", "detail"]),
        (STORE_DAMAGED, &["path", "detail"]),
        (STORE_READ_ONLY, &["path"]),
        (NOT_A_COLLECTION, &["path"]),
        (COLLECTION_EXISTS, &["path"]),
        (NOT_A_PROJECT, &["path"]),
        (PROJECT_EXISTS, &["path"]),
        (OTHER_DRIVE, &["path"]),
        (UNKNOWN_ENVIRONMENT, &["name"]),
        (AMBIGUOUS_ENVIRONMENT, &["name", "paths"]),
        (ENVIRONMENT_CYCLE, &[]),
        (ENVIRONMENT_IN_USE, &["name"]),
        (NOTHING_TO_RUN, &["path"]),
        (NOTHING_EXPECTED, &[]),
        (ACCESS_BEFORE_GONE, &[]),
        (VALUES_TO_TRY, &["max"]),
        (TRY_PLACE_GONE, &[]),
        (NO_FLOWS, &[]),
        (UNKNOWN_FLOW, &["name"]),
        (FLOW, &["detail"]),
        (DATA_FILE_INVALID, &["detail"]),
        (DATA_FILE_FORMAT, &["path"]),
        (UNKNOWN_COLLECTION, &[]),
        (ALREADY_SAVED, &[]),
        (NO_UPDATE, &[]),
        (UNKNOWN_ITEM, &[]),
        (NOT_A_FOLDER, &[]),
        (MOVE_INTO_ITSELF, &[]),
        (NAME_EMPTY, &[]),
        (RESPONSE_GONE, &[]),
        (EXAMPLE_NOT_TEXT, &[]),
        (COOKIE_NAME, &[]),
        (COOKIE_VALUE, &[]),
        (COOKIE_DOMAIN, &[]),
        (COOKIE_PATH, &[]),
    ];
}

#[cfg(test)]
#[path = "tests/text.rs"]
mod tests;
