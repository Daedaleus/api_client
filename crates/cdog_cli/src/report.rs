//! Reports of a run: text for people, JSON for programs, `JUnit` XML for CI.

use std::fmt::Write as _;

use cdog_app::view::{RunReport, RunResult, RunResultOutcome, RunStop};

use crate::texts::{Texts, keys};

pub(crate) const PASSED: &str = "✓";
pub(crate) const FAILED: &str = "✗";
/// Shown instead of a status when no response came.
pub(crate) const NO_STATUS: &str = "---";
/// Separator between folder and request names.
const PATH_SEPARATOR: &str = " / ";

/// One line per request and a summary.
pub(crate) fn text(
    report: &RunReport,
    collection: &str,
    environment: Option<&str>,
    error_status_fails: bool,
    texts: &Texts,
) -> String {
    let mut out = heading(collection, environment, texts);
    let width = report
        .results
        .iter()
        .map(|result| result.method.len())
        .max()
        .unwrap_or(0);
    let iterations = has_iterations(report);
    let mut iteration = 0;
    for result in &report.results {
        if iterations && result.iteration != iteration {
            iteration = result.iteration;
            out.push_str(&texts.get(keys::ITERATION, &[("number", &iteration.to_string())]));
            out.push('\n');
        }
        let mark = if result.passed(error_status_fails) {
            PASSED
        } else {
            FAILED
        };
        let name = result.path.join(PATH_SEPARATOR);
        let method = &result.method;
        let _ = match &result.outcome {
            RunResultOutcome::Response { status, elapsed_ms } => writeln!(
                out,
                "  {mark} {status} {method:<width$}  {name}  ({elapsed_ms} ms)"
            ),
            RunResultOutcome::Failed { error } => writeln!(
                out,
                "  {mark} {NO_STATUS} {method:<width$}  {name}  – {}",
                texts.text(error)
            ),
        };
        for test in &result.tests {
            let _ = match &test.message {
                None => writeln!(out, "      {PASSED} {}", test.name),
                Some(message) => writeln!(out, "      {FAILED} {}  – {message}", test.name),
            };
        }
    }
    if report.stopped == Some(RunStop::Failure) {
        out.push_str(&texts.get(keys::STOPPED, &[]));
        out.push('\n');
    }
    let failed = report.failed(error_status_fails);
    out.push_str(&summary(report.results.len(), failed, texts));
    let all_tests: Vec<_> = report
        .results
        .iter()
        .flat_map(|result| &result.tests)
        .collect();
    if !all_tests.is_empty() {
        let passed = all_tests.iter().filter(|test| test.passed).count();
        out.push_str(&tests_summary(all_tests.len(), passed, texts));
    }
    out
}

/// The first line: what runs, with which environment.
pub(crate) fn heading(collection: &str, environment: Option<&str>, texts: &Texts) -> String {
    let mut line = match environment {
        Some(environment) => texts.get(
            keys::HEADING_ENVIRONMENT,
            &[("collection", collection), ("environment", environment)],
        ),
        None => texts.get(keys::HEADING, &[("collection", collection)]),
    };
    line.push('\n');
    line
}

/// The line that counts the requests.
pub(crate) fn summary(total: usize, failed: usize, texts: &Texts) -> String {
    let mut line = texts.get(
        keys::SUMMARY,
        &[
            ("total", &total.to_string()),
            ("passed", &(total - failed).to_string()),
            ("failed", &failed.to_string()),
        ],
    );
    line.push('\n');
    line
}

/// The line that counts the tests.
pub(crate) fn tests_summary(total: usize, passed: usize, texts: &Texts) -> String {
    let mut line = texts.get(
        keys::TESTS,
        &[
            ("total", &total.to_string()),
            ("passed", &passed.to_string()),
            ("failed", &(total - passed).to_string()),
        ],
    );
    line.push('\n');
    line
}

/// The report as JSON, each result with `passed`.
pub(crate) fn json(report: &RunReport, error_status_fails: bool) -> String {
    let results: Vec<serde_json::Value> = report
        .results
        .iter()
        .map(|result| {
            let mut value = serde_json::to_value(result).unwrap_or_default();
            if let Some(object) = value.as_object_mut() {
                object.insert(
                    "passed".into(),
                    serde_json::Value::Bool(result.passed(error_status_fails)),
                );
            }
            value
        })
        .collect();
    let mut out = serde_json::to_string_pretty(&serde_json::json!({ "results": results }))
        .unwrap_or_default();
    out.push('\n');
    out
}

/// `JUnit` XML: one test suite; one test case per request (failed if it got
/// no response or an error status) and one per test of its scripts.
pub(crate) fn junit(
    report: &RunReport,
    collection: &str,
    error_status_fails: bool,
    texts: &Texts,
) -> String {
    let test_count = report
        .results
        .iter()
        .map(|result| result.tests.len())
        .sum::<usize>();
    let total = report.results.len() + test_count;
    let failed = report
        .results
        .iter()
        .map(|result| {
            usize::from(!result.responded(error_status_fails))
                + result.tests.iter().filter(|test| !test.passed).count()
        })
        .sum::<usize>();
    let seconds: u64 = report.results.iter().map(elapsed_ms).sum();
    let iterations = has_iterations(report);
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        "<testsuites><testsuite name=\"{}\" tests=\"{total}\" failures=\"{failed}\" time=\"{}\">",
        escape(collection),
        millis(seconds)
    );
    for result in &report.results {
        let (folders, name) = result
            .path
            .split_last()
            .map_or((&[][..], ""), |(name, folders)| (folders, name.as_str()));
        let classname = if folders.is_empty() {
            collection.to_owned()
        } else {
            folders.join(".")
        };
        let name = if iterations {
            format!("{} {name} [{}]", result.method, result.iteration)
        } else {
            format!("{} {name}", result.method)
        };
        let _ = write!(
            out,
            "  <testcase classname=\"{}\" name=\"{}\" time=\"{}\"",
            escape(&classname),
            escape(&name),
            millis(elapsed_ms(result))
        );
        if result.responded(error_status_fails) {
            out.push_str("/>\n");
        } else {
            let message = match &result.outcome {
                RunResultOutcome::Response { status, .. } => format!("HTTP {status}"),
                RunResultOutcome::Failed { error } => texts.text(error),
            };
            let _ = writeln!(
                out,
                "><failure message=\"{}\"/></testcase>",
                escape(&message)
            );
        }
        let suite = escape(&result.path.join("."));
        for test in &result.tests {
            let _ = write!(
                out,
                "  <testcase classname=\"{suite}\" name=\"{}\" time=\"0.000\"",
                escape(&test.name)
            );
            let _ = match &test.message {
                None => writeln!(out, "/>"),
                Some(message) => writeln!(
                    out,
                    "><failure message=\"{}\"/></testcase>",
                    escape(message)
                ),
            };
        }
    }
    out.push_str("</testsuite></testsuites>\n");
    out
}

/// Whether the run had more than one iteration, so results name theirs.
fn has_iterations(report: &RunReport) -> bool {
    report.results.iter().any(|result| result.iteration > 1)
}

fn elapsed_ms(result: &RunResult) -> u64 {
    match result.outcome {
        RunResultOutcome::Response { elapsed_ms, .. } => elapsed_ms,
        RunResultOutcome::Failed { .. } => 0,
    }
}

/// Milliseconds as `JUnit`'s seconds with three decimals.
pub(crate) fn millis(ms: u64) -> String {
    format!("{}.{:03}", ms / 1000, ms % 1000)
}

/// Text for an XML attribute.
pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
#[path = "tests/report.rs"]
mod tests;
