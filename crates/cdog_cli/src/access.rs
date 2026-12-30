//! The `access` subcommand: sends the requests with every role something is
//! expected of and reports the statuses that differ.

use std::fmt::Write as _;
use std::io::Write;

use cdog_app::AccessPlan;
use cdog_app::view::{AccessReport, AccessResult, RunResultOutcome};
use cdog_secrets::KeyConfig;

use crate::args::{AccessArgs, Format};
use crate::report::{FAILED, NO_STATUS, PASSED, escape, heading, summary};
use crate::texts::{Texts, keys};
use crate::{Outcome, Session};

/// Checks the expected statuses as `args` says and writes the report to
/// `out`, errors to `err`.
pub fn check_access(
    args: &AccessArgs,
    texts: &Texts,
    keys: KeyConfig,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Outcome {
    let Some(session) = Session::open(&args.collection, texts, keys, err) else {
        return Outcome::Error;
    };
    let plan = AccessPlan {
        environments: args.env.clone(),
        only: args.only.clone(),
        delay: std::time::Duration::from_millis(args.delay),
    };
    let checking = session.app.check_access(&session.collection.id, &plan);
    let report = match session.runtime.block_on(checking) {
        Ok(report) => report,
        Err(error) => return crate::fail(&error, texts, err),
    };
    let written = match args.format {
        Format::Text => text(&report, &session.collection.name, texts),
        Format::Json => json(&report),
        Format::Junit => junit(&report, &session.collection.name, texts),
    };
    let _ = out.write_all(written.as_bytes());
    if report.failed() == 0 {
        Outcome::Passed
    } else {
        Outcome::Failed
    }
}

/// The results below a heading per role.
fn text(report: &AccessReport, collection: &str, texts: &Texts) -> String {
    let mut out = heading(collection, None, texts);
    let mut role = "";
    for one in &report.results {
        if one.environment != role {
            role = &one.environment;
            let _ = writeln!(out, "{role}");
        }
        let mark = if one.passed() { PASSED } else { FAILED };
        let status = match &one.result.outcome {
            RunResultOutcome::Response { status, .. } => status.to_string(),
            RunResultOutcome::Failed { .. } => NO_STATUS.to_owned(),
        };
        let name = one.result.path.join(" / ");
        let _ = write!(out, "  {mark} {status} {} {name}", one.result.method);
        if let Some(message) = difference(one, texts) {
            let _ = write!(out, "  – {message}");
        }
        out.push('\n');
    }
    out.push_str(&summary(report.results.len(), report.failed(), texts));
    out
}

/// What is wrong with a result, if something is.
fn difference(one: &AccessResult, texts: &Texts) -> Option<String> {
    if one.passed() {
        return None;
    }
    Some(match (&one.result.outcome, one.expected) {
        (RunResultOutcome::Failed { error }, _) => texts.text(error),
        (RunResultOutcome::Response { .. }, Some(expected)) => {
            texts.get(keys::EXPECTED_STATUS, &[("status", &expected.to_string())])
        }
        (RunResultOutcome::Response { status, .. }, None) => format!("HTTP {status}"),
    })
}

/// The report as JSON, each result with `passed`.
fn json(report: &AccessReport) -> String {
    let result = |one: &AccessResult| {
        let mut value = serde_json::to_value(one).unwrap_or_default();
        if let Some(object) = value.as_object_mut() {
            object.insert("passed".into(), one.passed().into());
        }
        value
    };
    let results: Vec<_> = report.results.iter().map(result).collect();
    let mut out = serde_json::to_string_pretty(&serde_json::json!({ "results": results }))
        .unwrap_or_default();
    out.push('\n');
    out
}

/// `JUnit` XML: a test suite with one test case per role and request.
fn junit(report: &AccessReport, collection: &str, texts: &Texts) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        "<testsuites><testsuite name=\"{}\" tests=\"{}\" failures=\"{}\">",
        escape(collection),
        report.results.len(),
        report.failed()
    );
    for one in &report.results {
        let name = format!("{} {}", one.result.method, one.result.path.join(" / "));
        let _ = write!(
            out,
            "  <testcase classname=\"{}\" name=\"{}\"",
            escape(&one.environment),
            escape(&name)
        );
        let _ = match difference(one, texts) {
            None => writeln!(out, "/>"),
            Some(message) => writeln!(
                out,
                "><failure message=\"{}\"/></testcase>",
                escape(&message)
            ),
        };
    }
    out.push_str("</testsuite></testsuites>\n");
    out
}

#[cfg(test)]
#[path = "tests/access.rs"]
mod tests;
