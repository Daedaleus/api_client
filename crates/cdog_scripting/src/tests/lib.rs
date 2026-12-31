use cdog_app::ports::ScriptRequest;
use cdog_domain::script::ScriptPhase;

use super::*;

#[tokio::test]
async fn the_runner_runs_scripts_off_the_async_threads() {
    let runner = QuickJsRunner::new(Limits::default());
    let outcome = runner
        .run(ScriptJob {
            phase: ScriptPhase::PreRequest,
            source: "log(req.method)".into(),
            request: ScriptRequest {
                method: "GET".into(),
                ..ScriptRequest::default()
            },
            response: None,
            variables: Vec::new(),
        })
        .await
        .unwrap();
    assert_eq!(outcome.logs, ["GET"]);
}

/// Everything the declarations promise is defined by the prelude.
#[test]
fn declarations_and_prelude_match() {
    let prelude = include_str!("../prelude.js");
    for global in [
        "req", "res", "env", "cdog", "log", "console", "test", "expect",
    ] {
        assert!(
            API_DECLARATIONS.contains(&format!("declare const {global}:"))
                || API_DECLARATIONS.contains(&format!("declare function {global}(")),
            "{global} not declared"
        );
        assert!(
            prelude.contains(&format!("define('{global}'")),
            "{global} not defined"
        );
    }
    for member in [
        "getHeader",
        "setHeader",
        "removeHeader",
        "headers",
        "text",
        "json",
        "timeMs",
        "status",
        "has",
        "get",
        "set",
        "now",
        "today",
        "uuid",
        "randomInt",
        "randomString",
        "randomEmail",
    ] {
        assert!(API_DECLARATIONS.contains(member), "{member} not declared");
        assert!(prelude.contains(member), "{member} not implemented");
    }
}

/// Records the tests of a flow; there is nothing to send.
#[derive(Clone, Default)]
struct Tests(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

impl FlowHost for Tests {
    fn send(
        &self,
        _: cdog_app::ports::FlowSend,
    ) -> impl Future<Output = Result<cdog_app::ports::FlowReply, String>> + Send {
        std::future::ready(Err("nothing to send".into()))
    }
    fn data_file(&self, name: &str) -> Result<Vec<cdog_app::ports::FlowRow>, String> {
        Err(name.into())
    }

    fn test_finished(&self, test: cdog_app::ports::FlowTest) {
        self.0.lock().unwrap().push(test.name);
    }
}

#[tokio::test]
async fn the_runner_runs_flows() {
    let tests = Tests::default();
    let job = FlowJob {
        source: "test('a', () => {});".into(),
        ..FlowJob::default()
    };
    let result = QuickJsRunner::default().run_flow(job, tests.clone()).await;
    assert_eq!(result, Ok(()));
    assert_eq!(*tests.0.lock().unwrap(), ["a"]);
}

#[test]
fn flow_declarations_and_implementation_match() {
    let implementation = include_str!("../flow.js");
    for global in ["send", "test", "step", "dataFile"] {
        let declared = [
            format!("declare function {global}("),
            format!("declare function {global}<"),
            format!("declare const {global}:"),
        ];
        assert!(declared.iter().any(|text| FLOW_DECLARATIONS.contains(text)));
        assert!(implementation.contains(&format!("define('{global}'")));
    }
    for option in ["variables", "headers", "body"] {
        assert!(FLOW_DECLARATIONS.contains(&format!("  {option}?:")));
        assert!(implementation.contains(&format!("'{option}'")));
    }
}
