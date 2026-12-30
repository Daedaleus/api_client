//! Names and versions of the collection format (`docs/format/v1.md`).

/// `format` of `collection.toml`.
pub const COLLECTION_FORMAT: &str = "cdog/collection";
/// `format` of `folder.toml`.
pub const FOLDER_FORMAT: &str = "cdog/folder";
/// `format` of environment files.
pub const ENVIRONMENT_FORMAT: &str = "cdog/environment";
/// `format` of request files.
pub const REQUEST_FORMAT: &str = "cdog/request";
/// `format` of the response examples next to a request file.
pub const EXAMPLES_FORMAT: &str = "cdog/examples";
/// `format` of the record of what a collection was imported from.
pub const SOURCE_FORMAT: &str = "cdog/source";
/// `format` of the statuses expected per role.
pub const ACCESS_FORMAT: &str = "cdog/access";
/// `format` of the documented responses.
pub const SCHEMA_FORMAT: &str = "cdog/schema";
/// `format` of `project.toml`.
pub const PROJECT_FORMAT: &str = "cdog/project";
/// Added to a request's file stem for its examples file
/// (`login.toml` → `login.examples.toml`).
pub const EXAMPLES_SUFFIX: &str = ".examples";

/// The format version this program writes and fully understands.
pub const CURRENT_VERSION: i64 = 1;

use cdog_app::ports::PROTOS_FOLDER;

/// Settings file in the collection root.
pub const COLLECTION_FILE: &str = "collection.toml";
/// Optional settings file in a folder of the collection.
pub const FOLDER_FILE: &str = "folder.toml";
/// File that groups collections to a project.
pub const PROJECT_FILE: &str = "project.toml";
/// Extension of collection files.
pub const EXTENSION: &str = "toml";

/// Folder names in the collection root that are not part of the request
/// tree; new request folders get another name.
pub const RESERVED_ROOT_FOLDERS: [&str; 4] = [
    ENVIRONMENTS_FOLDER,
    SECRETS_FOLDER,
    FLOWS_FOLDER,
    PROTOS_FOLDER,
];

/// Folder in the collection root that holds the environment files.
pub const ENVIRONMENTS_FOLDER: &str = "environments";
/// Folder in the collection root with the encrypted secrets of each
/// environment (`secrets/dev.age` belongs to `environments/dev.toml`).
pub const SECRETS_FOLDER: &str = "secrets";
/// Folder in the collection root that holds the flow files.
pub const FLOWS_FOLDER: &str = "flows";
/// End of the name of a flow file (`order.flow.ts`).
pub const FLOW_SUFFIX: &str = ".flow.ts";
/// Name (without extension) of the secrets file of the collection itself,
/// in [`SECRETS_FOLDER`]. No environment can be called that: hidden files
/// are no environments.
pub const COLLECTION_SECRETS: &str = ".collection";
/// Extension of encrypted secrets files.
pub const SECRETS_EXTENSION: &str = "age";
/// File in the collection root listing who secrets are encrypted for.
pub const RECIPIENTS_FILE: &str = ".age-recipients";

/// File in the collection root recording what it was imported from.
pub const SOURCE_FILE: &str = ".source.toml";
/// File in the collection root with the statuses expected per role.
pub const ACCESS_FILE: &str = ".access.toml";
/// The documented responses of an imported description.
pub const SCHEMA_FILE: &str = ".schema.json";

/// Body types in request files.
pub mod body_type {
    /// JSON text.
    pub const JSON: &str = "json";
    /// Plain text.
    pub const TEXT: &str = "text";
    /// URL-encoded form fields.
    pub const FORM: &str = "form";
    /// Multipart form data.
    pub const MULTIPART: &str = "multipart";
    /// The contents of a file.
    pub const BINARY: &str = "binary";
    /// A GraphQL query.
    pub const GRAPHQL: &str = "graphql";
}

/// Whether a directory entry is part of the request tree at all: hidden
/// entries (`.git`, `.age-recipients` …) are not.
#[must_use]
pub fn is_visible(name: &str) -> bool {
    !name.starts_with('.')
}
