//! One flow run: like a request script (see `engine`), but with `send` and
//! tests that run one after another. The engine's thread waits while the
//! host sends a request, so the flow needs no event loop.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use cdog_app::ports::{
    FlowEntry, FlowEvent, FlowHost, FlowJob, FlowOverrides, FlowReply, FlowRow, FlowSend, FlowTest,
    ScriptError,
};
use rquickjs::{Ctx, Exception, Function, Object};
use serde::Deserialize;
use serde_json::json;
use tokio::runtime::Handle;

use crate::engine::{
    CHAI, Limits, PRELUDE, Watch, XML, define_dynamic, describe, run_wrapped, sandbox, script_line,
};
use crate::strip::{Stripped, strip};

/// What flows add to the script API, see `flow.js`.
const FLOW: &str = include_str!("flow.js");
/// Runs the collected tests once the file itself ran.
const RUN_TESTS: &str = "__run()";
/// How often a waiting `send` looks whether the flow should stop.
const STOP_CHECK: Duration = Duration::from_millis(50);

/// The argument of `__send`.
#[derive(Debug, Deserialize)]
struct SendInput {
    path: String,
    variables: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    body: Option<String>,
    set: Vec<(String, String)>,
}

/// The argument of `__finished`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FinishedInput {
    name: String,
    failure: Option<FailureInput>,
    retried: Vec<FailureInput>,
    timeline: Vec<EntryInput>,
    set: Vec<(String, String)>,
    elapsed_ms: u64,
}

/// An entry of the timeline.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EntryInput {
    depth: u32,
    start_ms: u64,
    elapsed_ms: u64,
    event: EventInput,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum EventInput {
    Step {
        name: String,
        failure: Option<FailureInput>,
    },
    Request,
    Check {
        text: String,
        passed: bool,
    },
    Log {
        text: String,
    },
    Retry {
        attempt: u32,
    },
}

#[derive(Debug, Deserialize)]
struct FailureInput {
    message: String,
    stack: String,
}

/// Runs `job` to the end (blocking); requests are sent on `runtime`.
pub(crate) fn run_flow(
    job: &FlowJob,
    host: impl FlowHost,
    limits: Limits,
    runtime: &Handle,
) -> Result<(), ScriptError> {
    let stripped = Rc::new(strip(&job.source)?);
    let watch = Watch::new(limits, Some(Arc::clone(&job.cancel)));
    sandbox(&stripped, limits, &watch, |ctx| {
        prepare(ctx, job, Rc::new(host), &watch, runtime, &stripped)
            .map_err(|error| describe(ctx, &error))?;
        run_wrapped(ctx, &stripped.code, RUN_TESTS)
    })
}

/// Defines the API of flows.
fn prepare<H: FlowHost>(
    ctx: &Ctx<'_>,
    job: &FlowJob,
    host: Rc<H>,
    watch: &Watch,
    runtime: &Handle,
    stripped: &Rc<Stripped>,
) -> rquickjs::Result<()> {
    let input = json!({
        "flow": true,
        "request": { "method": "", "url": "", "headers": [], "body": null },
        "variables": job
            .variables
            .iter()
            .map(|(name, value)| (name.clone(), serde_json::Value::from(value.as_str())))
            .collect::<serde_json::Map<_, _>>(),
    });
    let globals = ctx.globals();
    globals.set("__input", input.to_string())?;
    let settings = Object::new(ctx.clone())?;
    settings.set("retries", job.retries)?;
    globals.set("__flow", settings)?;
    let files = Rc::clone(&host);
    globals.set(
        "__dataFile",
        Function::new(ctx.clone(), move |name: String| {
            rows_json(files.data_file(&name))
        })?,
    )?;
    let sender = Rc::clone(&host);
    let (send_watch, runtime) = (watch.clone(), runtime.clone());
    globals.set(
        "__send",
        Function::new(ctx.clone(), move |ctx: Ctx<'_>, text: String| {
            let input: SendInput = parse(&ctx, &text)?;
            let reply =
                runtime.block_on(unless_stopped(sender.send(flow_send(input)), &send_watch));
            match reply {
                Some(reply) => Ok(reply_json(&reply)),
                None => Err(stopped(&ctx)),
            }
        })?,
    )?;
    let (watch, stripped) = (watch.clone(), Rc::clone(stripped));
    globals.set(
        "__finished",
        Function::new(ctx.clone(), move |ctx: Ctx<'_>, text: String| {
            // What a stopped test reports is about being stopped.
            if watch.is_over() {
                return Err(stopped(&ctx));
            }
            host.test_finished(flow_test(parse(&ctx, &text)?, &stripped));
            Ok(())
        })?,
    )?;
    define_dynamic(ctx)?;
    ctx.eval::<(), _>(CHAI)?;
    ctx.eval::<(), _>(XML)?;
    ctx.eval::<(), _>(PRELUDE)?;
    ctx.eval::<(), _>(FLOW)
}

/// `future`, or `None` if the flow has to stop before it is done.
async fn unless_stopped<T>(future: impl Future<Output = T>, watch: &Watch) -> Option<T> {
    let mut future = std::pin::pin!(future);
    loop {
        if let Ok(value) = tokio::time::timeout(STOP_CHECK, &mut future).await {
            return Some(value);
        }
        if watch.is_over() {
            return None;
        }
    }
}

fn parse<T: for<'de> Deserialize<'de>>(ctx: &Ctx<'_>, text: &str) -> rquickjs::Result<T> {
    serde_json::from_str(text).map_err(|error| Exception::throw_message(ctx, &error.to_string()))
}

/// Ends the script; the caller reports why (see `Watch`).
fn stopped(ctx: &Ctx<'_>) -> rquickjs::Error {
    Exception::throw_message(ctx, "the flow was stopped")
}

fn flow_send(input: SendInput) -> FlowSend {
    FlowSend {
        path: input.path,
        overrides: FlowOverrides {
            variables: input.variables,
            headers: input.headers,
            body: input.body,
        },
        set: input.set,
    }
}

fn rows_json(rows: Result<Vec<FlowRow>, String>) -> String {
    match rows {
        Err(message) => json!({ "error": message }),
        Ok(rows) => json!({ "rows": rows }),
    }
    .to_string()
}

fn reply_json(reply: &Result<FlowReply, String>) -> String {
    match reply {
        Err(message) => json!({ "error": message }),
        Ok(FlowReply {
            response,
            variables,
        }) => json!({
            "response": {
                "status": response.status,
                "timeMs": response.time_ms,
                "headers": response.headers,
                "body": response.body,
            },
            "variables": variables,
        }),
    }
    .to_string()
}

/// The test's result; a failure names its line in the flow.
fn flow_test(input: FinishedInput, stripped: &Stripped) -> FlowTest {
    let message = |failure: FailureInput| match script_line(&failure.stack, stripped) {
        Some(line) => format!("{} (line {line})", failure.message),
        None => failure.message,
    };
    FlowTest {
        name: input.name,
        failure: input.failure.map(message),
        retried: input.retried.into_iter().map(message).collect(),
        timeline: input
            .timeline
            .into_iter()
            .map(|entry| FlowEntry {
                depth: entry.depth,
                start_ms: entry.start_ms,
                elapsed_ms: entry.elapsed_ms,
                event: match entry.event {
                    EventInput::Step { name, failure } => FlowEvent::Step {
                        name,
                        failure: failure.map(message),
                    },
                    EventInput::Request => FlowEvent::Request,
                    EventInput::Check { text, passed } => FlowEvent::Check { text, passed },
                    EventInput::Log { text } => FlowEvent::Log { text },
                    EventInput::Retry { attempt } => FlowEvent::Retry { attempt },
                },
            })
            .collect(),
        set: input.set,
        elapsed_ms: input.elapsed_ms,
    }
}

#[cfg(test)]
#[path = "tests/flow.rs"]
mod tests;
