//! A collection as a Playwright test file (`@playwright/test`, `request`
//! fixture): one test per request, one `describe` per folder.
//!
//! - this file: [`to_playwright`], walking the tree and the file's frame.
//! - `code`: the pieces of TypeScript – variables, scripts, auth, bodies.
//! - `runtime.ts`: copied into the file; sends a request the way the client
//!   does (variables, path variables, auth, scripts with `req`, `res`,
//!   `env`, `test` and `expect`).
//!
//! Secret values are never written: a secret becomes
//! `process.env.NAME`, and the names are listed for a `.env.example`. What
//! Playwright cannot do the same way is reported: OAuth 2, Digest and AWS
//! auth, and scripts written for Postman's or Bruno's API.

mod code;

use std::fmt::Write as _;

use ac_domain::auth::{self, Auth};
use ac_domain::collection::{Collection, Folder, Item, Request};
use ac_domain::environment::Environment;
use ac_domain::tls::{CertificateCheck, checks_certificates};
use ac_domain::transport::{self, TransportSettings};

use crate::import::{Skipped, SkippedKind};
use code::{Secrets, literal};

/// The runtime part of every exported file.
const RUNTIME: &str = include_str!("runtime.ts");

/// A collection as Playwright tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaywrightExport {
    /// The test file (`.spec.ts`).
    pub spec: String,
    /// The lines of a `.env.example` naming the environment variables the
    /// secrets are read from; `None` without secrets.
    pub env_example: Option<String>,
    /// What was not carried over, in the order it was met.
    pub left_out: Vec<Skipped>,
}

/// The settings around a request: the folders from the outside in.
struct Around<'a> {
    collection: &'a Collection,
    folders: Vec<&'a Folder>,
}

impl Around<'_> {
    /// Auth, request first and outwards.
    fn auth<'b>(&'b self, request: &'b Request) -> &'b Auth {
        let folders = self.folders.iter().rev().map(|folder| &folder.auth);
        auth::effective(
            std::iter::once(&request.auth)
                .chain(folders)
                .chain(std::iter::once(&self.collection.auth)),
        )
    }

    fn transport<'b>(
        &'b self,
        request: &'b Request,
    ) -> impl Iterator<Item = &'b TransportSettings> {
        std::iter::once(&request.transport)
            .chain(self.folders.iter().rev().map(|folder| &folder.transport))
            .chain(std::iter::once(&self.collection.transport))
    }

    fn certificate_checks(&self, request: &Request) -> Vec<CertificateCheck> {
        std::iter::once(request.certificate_check)
            .chain(
                self.folders
                    .iter()
                    .rev()
                    .map(|folder| folder.certificate_check),
            )
            .chain(std::iter::once(self.collection.certificate_check))
            .collect()
    }
}

/// `collection` as Playwright tests, with the variables of `environment`.
#[must_use]
pub fn to_playwright(
    collection: &Collection,
    environment: Option<&Environment>,
) -> PlaywrightExport {
    let mut out = Writer {
        text: String::new(),
        secrets: Secrets::default(),
        left_out: Vec::new(),
        folders: 0,
    };
    out.frame(collection, environment);
    out.check_auth(&collection.name, &collection.auth);
    let collection_scope = out.scope(&collection.name, &collection.variables, &collection.scripts);
    let _ = writeln!(out.text, "const collection: Scope = {collection_scope};");
    let environment_scope = match environment {
        Some(environment) => {
            let variables =
                out.secrets
                    .layer(&environment.name, &environment.variables, &mut out.left_out);
            format!("{{ variables: {variables}, before: null, after: null }}")
        }
        None => String::from("{ variables: {}, before: null, after: null }"),
    };
    let _ = writeln!(
        out.text,
        "const environment: Scope = {environment_scope};\n"
    );
    let around = Around {
        collection,
        folders: Vec::new(),
    };
    let _ = writeln!(
        out.text,
        "test.describe({}, () => {{",
        literal(&collection.name)
    );
    out.items(
        &collection.items,
        &around,
        &["collection", "environment"],
        1,
    );
    out.text.push_str("});\n");

    let env_example = out.secrets.env_example(&collection.name);
    PlaywrightExport {
        spec: out.text,
        env_example,
        left_out: out.left_out,
    }
}

struct Writer {
    text: String,
    secrets: Secrets,
    left_out: Vec<Skipped>,
    /// Folders written so far (for unique constant names).
    folders: usize,
}

impl Writer {
    /// The header comment, imports and the runtime.
    fn frame(&mut self, collection: &Collection, environment: Option<&Environment>) {
        let _ = writeln!(
            self.text,
            "// Playwright tests generated from the collection {}{}.",
            literal(&collection.name),
            environment.map_or_else(String::new, |environment| format!(
                " with the environment {}",
                literal(&environment.name)
            )),
        );
        self.text.push_str(
            "// Run them with `npx playwright test` (needs `@playwright/test`).\n\
             // Secrets are never written here: they are read from environment variables\n\
             // (see .env.example). Variables set by scripts are kept for the later tests of\n\
             // this file while they pass; Playwright starts over after a failed test.\n\
             // Relative file paths of bodies are read from COLLECTION_DIR (default: here).\n\n\
             import { test, expect, type APIRequestContext } from '@playwright/test';\n\
             import fs from 'node:fs';\n\
             import path from 'node:path';\n\n",
        );
        self.text.push_str(RUNTIME);
        self.text.push_str("\n// --- The collection ----------------------------------------------------------\n\n");
    }

    fn items(&mut self, items: &[Item], around: &Around<'_>, scopes: &[&str], depth: usize) {
        for item in items {
            match item {
                Item::Folder(folder) => self.folder(folder, around, scopes, depth),
                Item::Request(request) => self.request(request, around, scopes, depth),
            }
        }
    }

    fn folder(&mut self, folder: &Folder, around: &Around<'_>, scopes: &[&str], depth: usize) {
        let indent = "  ".repeat(depth);
        self.folders += 1;
        let name = format!("folder{}", self.folders);
        self.check_auth(&folder.name, &folder.auth);
        let scope = self.scope(&folder.name, &folder.variables, &folder.scripts);
        let _ = writeln!(
            self.text,
            "{indent}test.describe({}, () => {{",
            literal(&folder.name)
        );
        let _ = writeln!(self.text, "{indent}  const {name}: Scope = {scope};");
        let mut inner = Around {
            collection: around.collection,
            folders: around.folders.clone(),
        };
        inner.folders.push(folder);
        let mut scopes = scopes.to_vec();
        scopes.push(&name);
        self.items(&folder.items, &inner, &scopes, depth + 1);
        let _ = writeln!(self.text, "{indent}}});");
    }

    fn request(&mut self, request: &Request, around: &Around<'_>, scopes: &[&str], depth: usize) {
        let indent = "  ".repeat(depth);
        self.check_auth(&request.name, &request.auth);
        let own = self.scope(&request.name, &request.variables, &request.scripts);
        let effective = transport::effective(around.transport(request));
        let ignore_tls = !checks_certificates(around.certificate_checks(request));
        let call = [
            format!("method: {}", literal(request.method.as_str())),
            format!("url: {}", literal(&request.url)),
            format!("pathParams: {}", code::path_params(request)),
            format!("headers: {}", code::headers(request)),
            format!("body: {}", code::body(&request.body)),
            format!("auth: {}", code::auth(around.auth(request))),
            format!("scopes: [{}, {own}]", scopes.join(", ")),
            format!("followRedirects: {}", effective.follow_redirects),
            format!("ignoreHTTPSErrors: {ignore_tls}"),
            format!("timeoutMs: {}", effective.timeout.as_millis()),
        ];
        let _ = writeln!(
            self.text,
            "{indent}test({}, async ({{ request }}) => {{\n{indent}  await send(request, {{\n{indent}    {},\n{indent}  }});\n{indent}}});",
            literal(&request.name),
            call.join(&format!(",\n{indent}    ")),
        );
    }

    /// Variables and scripts of one place as a `Scope` literal.
    fn scope(
        &mut self,
        item: &str,
        variables: &[ac_domain::environment::Variable],
        scripts: &ac_domain::script::Scripts,
    ) -> String {
        let variables = self.secrets.layer(item, variables, &mut self.left_out);
        let before = code::script(item, &scripts.pre_request, &mut self.left_out);
        let after = code::script(item, &scripts.post_response, &mut self.left_out);
        format!("{{ variables: {variables}, before: {before}, after: {after} }}")
    }

    /// Reports auth Playwright is not given here.
    fn check_auth(&mut self, item: &str, auth: &Auth) {
        if let Some(kind) = code::unsupported_auth(auth) {
            self.left_out.push(Skipped {
                item: item.to_owned(),
                what: SkippedKind::Auth(kind.to_owned()),
            });
        }
    }
}

#[cfg(test)]
#[path = "../../tests/playwright.rs"]
mod tests;
