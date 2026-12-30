//! The `flows` subcommand: runs the flows of a collection and reports their
//! tests as text, JSON or `JUnit` XML.

use std::fmt::Write as _;
use std::io::Write;

use cdog_app::FlowPlan;
use cdog_app::view::{
    FlowReport, FlowRequestResult, FlowResult, FlowTestResult, FlowTimelineEvent, RunResultOutcome,
};
use cdog_secrets::KeyConfig;

use crate::args::{FlowsArgs, Format};
use crate::report::{FAILED, NO_STATUS, PASSED, escape, heading, millis, tests_summary};
use crate::texts::{Texts, keys};
use crate::{Outcome, Session};

/// Runs the flows as `args` says and writes the report to `out`, errors to
/// `err`.
pub fn run_flows(
    args: &FlowsArgs,
    texts: &Texts,
    keys: KeyConfig,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Outcome {
    let Some(session) = Session::open(&args.collection, texts, keys, err) else {
        return Outcome::Error;
    };
    let plan = FlowPlan {
        environment: args.env.clone(),
        only: args.only.clone(),
        retries: args.retries,
    };
    let running = session.app.run_flows(&session.collection.id, &plan);
    let report = match session.runtime.block_on(running) {
        Ok(report) => report,
        Err(error) => return crate::fail(&error, texts, err),
    };
    let collection = &session.collection.name;
    let written = match args.format {
        Format::Text => text(&report, collection, args.env.as_deref(), texts),
        Format::Json => json(&report),
        Format::Junit => junit(&report, texts),
    };
    let _ = out.write_all(written.as_bytes());
    if report.passed() {
        Outcome::Passed
    } else {
        Outcome::Failed
    }
}

fn mark(passed: bool) -> &'static str {
    if passed { PASSED } else { FAILED }
}

/// Flows with their tests; a failed test also with what happened in it.
fn text(report: &FlowReport, collection: &str, environment: Option<&str>, texts: &Texts) -> String {
    let mut out = heading(collection, environment, texts);
    for flow in &report.flows {
        let _ = writeln!(out, "{}", flow.name);
        for test in &flow.tests {
            write_test(&mut out, test, texts);
        }
        if let Some(error) = &flow.error {
            let _ = writeln!(out, "  {FAILED} {}", texts.text(error));
        }
    }
    let all: Vec<_> = report.flows.iter().flat_map(|flow| &flow.tests).collect();
    let passed = all.iter().filter(|test| test.passed()).count();
    out.push_str(&tests_summary(all.len(), passed, texts));
    out
}

fn write_test(out: &mut String, test: &FlowTestResult, texts: &Texts) {
    let mark = mark(test.passed());
    let _ = write!(out, "  {mark} {}  ({} ms)", test.name, test.elapsed_ms);
    if !test.retried.is_empty() {
        let _ = write!(out, "  – {}", retried(test, texts));
    }
    let Some(failure) = &test.failure else {
        out.push('\n');
        return;
    };
    let _ = writeln!(out, "  – {failure}");
    for entry in &test.timeline {
        let depth = usize::try_from(entry.depth).unwrap_or_default();
        let _ = write!(out, "      {}", "  ".repeat(depth));
        let _ = match &entry.event {
            FlowTimelineEvent::Step { name, failure } => {
                let mark = self::mark(failure.is_none());
                writeln!(out, "{mark} {name}  ({} ms)", entry.elapsed_ms)
            }
            FlowTimelineEvent::Check { text, passed } => {
                writeln!(out, "{} {text}", self::mark(*passed))
            }
            FlowTimelineEvent::Log { text } => writeln!(out, "> {text}"),
            FlowTimelineEvent::Retry { attempt } => {
                let number = attempt.to_string();
                writeln!(
                    out,
                    "{}",
                    texts.get(keys::FLOW_ATTEMPT, &[("number", &number)])
                )
            }
            FlowTimelineEvent::Request { request } => write_request(out, request, texts),
        };
    }
}

fn write_request(out: &mut String, request: &FlowRequestResult, texts: &Texts) -> std::fmt::Result {
    let (method, path) = (&request.method, &request.path);
    match &request.outcome {
        RunResultOutcome::Response { status, elapsed_ms } => {
            writeln!(out, "{status} {method}  {path}  ({elapsed_ms} ms)")
        }
        RunResultOutcome::Failed { error } => {
            writeln!(out, "{NO_STATUS} {method}  {path}  – {}", texts.text(error))
        }
    }
}

fn retried(test: &FlowTestResult, texts: &Texts) -> String {
    let count = test.retried.len().to_string();
    texts.get(keys::FLOW_RETRIED, &[("count", &count)])
}

/// The report as JSON, each flow and test with `passed`.
fn json(report: &FlowReport) -> String {
    let with_passed = |value: serde_json::Result<serde_json::Value>, passed: bool| {
        let mut value = value.unwrap_or_default();
        value["passed"] = passed.into();
        value
    };
    let flows: Vec<_> = report
        .flows
        .iter()
        .map(|flow| {
            let mut value = with_passed(serde_json::to_value(flow), flow.passed());
            value["tests"] = flow
                .tests
                .iter()
                .map(|test| with_passed(serde_json::to_value(test), test.passed()))
                .collect();
            value
        })
        .collect();
    let mut out =
        serde_json::to_string_pretty(&serde_json::json!({ "flows": flows })).unwrap_or_default();
    out.push('\n');
    out
}

/// `JUnit` XML: a test suite per flow, a test case per test. A flow that
/// broke off has another, failed test case with its own name.
fn junit(report: &FlowReport, texts: &Texts) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites>\n");
    for flow in &report.flows {
        let cases = cases(flow, texts);
        let failures = cases.iter().filter(|case| case.failure.is_some()).count();
        let elapsed = cases.iter().map(|case| case.elapsed_ms).sum();
        let suite = escape(&flow.name);
        let _ = writeln!(
            out,
            "<testsuite name=\"{suite}\" tests=\"{}\" failures=\"{failures}\" time=\"{}\">",
            cases.len(),
            millis(elapsed)
        );
        for case in cases {
            let _ = write!(
                out,
                "  <testcase classname=\"{suite}\" name=\"{}\" time=\"{}\"",
                escape(&case.name),
                millis(case.elapsed_ms)
            );
            let _ = match case.failure {
                None => writeln!(out, "/>"),
                Some(message) => writeln!(
                    out,
                    "><failure message=\"{}\"/></testcase>",
                    escape(&message)
                ),
            };
        }
        out.push_str("</testsuite>\n");
    }
    out.push_str("</testsuites>\n");
    out
}

struct Case {
    name: String,
    elapsed_ms: u64,
    failure: Option<String>,
}

fn cases(flow: &FlowResult, texts: &Texts) -> Vec<Case> {
    let finished = flow.tests.iter().map(|test| Case {
        name: test.name.clone(),
        elapsed_ms: test.elapsed_ms,
        failure: test.failure.clone(),
    });
    let broken = flow.error.iter().map(|error| Case {
        name: flow.name.clone(),
        elapsed_ms: 0,
        failure: Some(texts.text(error)),
    });
    finished.chain(broken).collect()
}

#[cfg(test)]
#[path = "tests/flows.rs"]
mod tests;
