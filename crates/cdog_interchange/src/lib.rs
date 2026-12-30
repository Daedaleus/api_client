//! Import and export: converting between this program's requests and other
//! tools' formats. Pure conversions on domain types – no files, no network;
//! the application layer decides where text comes from and goes to.
//!
//! - [`curl`]: a resolved request as a cURL command, and a pasted cURL
//!   command as a request.
//! - [`import`]: importing a collection, the format detected from the
//!   file – `postman` (Postman collections v2.1, v2.0), `insomnia`
//!   (Insomnia exports, format 4 and 5), `har` (recorded browser requests),
//!   `openapi` (`OpenAPI` 3.0 and 3.1 descriptions, JSON or YAML) or `wsdl`
//!   (SOAP services, WSDL 1.1).
//!
//! - [`bruno`]: Bruno collections (a folder of `.bru` files) with their
//!   environments.
//! - [`export`]: a collection in another tool's format (Postman v2.1).
//! - [`snippet`]: a resolved request as code (cURL, JavaScript, Python, Go,
//!   `HTTPie`).
//! - [`files`]: a description spread over several files.
//! - [`update`]: a collection compared with a newer version of what it was
//!   imported from.
//! - [`contract`]: what a description promises about responses, and whether
//!   one keeps to it.
//! - [`signalr`]: captured messages of `SignalR` hubs and Blazor Server apps in
//!   a readable form.
//! - [`data_file`]: CSV and JSON data files of a run, one row of variables
//!   per iteration.

pub mod bruno;
pub mod contract;
pub mod curl;
pub mod data_file;
pub mod export;
pub mod files;
mod graphql;
mod har;
pub mod import;
mod insomnia;
mod openapi;
mod postman;
pub mod signalr;
pub mod snippet;
mod table;
pub mod update;
mod wsdl;

pub use files::ImportFiles;
pub use import::{
    ImportError, Imported, ItemSetting, Skipped, SkippedKind, import_collection,
    import_collection_from,
};
