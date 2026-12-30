//! Domain model of the API client.
//!
//! Pure types and rules without I/O, async or UI dependencies, so every other
//! crate can build on it and everything here is easy to test.
//!
//! Modules:
//! - [`protocol`]: values from the HTTP protocol (methods, status codes,
//!   header names) as types.
//! - [`access`]: the status every role is expected to get.
//! - [`auth`]: how requests authenticate, inherited from folders and the
//!   collection.
//! - [`collection`]: collections, folders and saved requests as the user
//!   edits them.
//! - [`cookie`]: cookies a server sets, kept and sent back like a browser
//!   does.
//! - [`dynamic`]: values made anew for every request (`{{$uuid}}`).
//! - [`environment`]: environments, variables and `{{name}}` placeholders.
//! - [`environment_tree`]: environments that belong to other ones.
//! - [`params`]: path variables (`/users/:id`) and switched-off query
//!   parameters.
//! - [`product`]: the names of the app and its files, former ones included.
//! - [`scope`]: which value wins when variables are defined in several
//!   places (collection, environment, folders, request).
//! - [`tls`]: whether server certificates are checked (inherited).
//! - [`transport`]: redirects and time limit of requests (inherited).
//! - [`source`]: where an imported collection came from, for updating it.
//! - [`usage`]: which variables the requests expect from an environment.
//! - [`example`]: responses kept with a request as examples.
//! - [`exchange`]: one HTTP exchange – the request as sent and the response
//!   as received.

pub mod access;
pub mod auth;
pub mod collection;
pub mod cookie;
pub mod dynamic;
pub mod environment;
pub mod environment_tree;
pub mod example;
pub mod exchange;
pub mod params;
pub mod product;
pub mod protocol;
pub mod scope;
pub mod script;
pub mod source;
pub mod tls;
pub mod transport;
pub mod usage;
