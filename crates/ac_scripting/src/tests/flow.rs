use std::sync::Mutex;
use std::sync::atomic::Ordering;

use ac_app::ports::ScriptResponse;

use super::*;

/// Answers every request with its path as body and records what happens.
#[derive(Default, Clone)]
struct Host {
    sent: Arc<Mutex<Vec<FlowSend>>>,
    tests: Arc<Mutex<Vec<FlowTest>>>,
    /// Requests to this path never get an answer.
    hangs: Option<&'static str>,
}

impl FlowHost for Host {
    async fn send(&self, send: FlowSend) -> Result<FlowReply, String> {
        self.sent.lock().unwrap().push(send.clone());
        if self.hangs == Some(send.path.as_str()) {
            std::future::pending::<()>().await;
        }
        if send.path == "Missing" {
            return Err("no request \"Missing\"".into());
        }
        Ok(FlowReply {
            response: ScriptResponse {
                status: 201,
                headers: vec![("X-Path".into(), send.path.clone())],
                body: json!({ "path": send.path }).to_string(),
                time_ms: 7,
            },
            variables: vec![("token".into(), "from-script".into())],
        })
    }

    fn test_finished(&self, test: FlowTest) {
        self.tests.lock().unwrap().push(test);
    }
}

impl Host {
    /// Names and failures of the finished tests.
    fn results(&self) -> Vec<(String, Option<String>)> {
        let tests = self.tests.lock().unwrap();
        tests
            .iter()
            .map(|test| (test.name.clone(), test.failure.clone()))
            .collect()
    }
}

const LIMITS: Limits = Limits {
    time: Duration::from_secs(5),
    memory: 64 * 1024 * 1024,
};

fn job(source: &str) -> FlowJob {
    FlowJob {
        source: source.into(),
        variables: vec![("user".into(), "alice".into())],
        cancel: Arc::default(),
    }
}

async fn run_with(host: &Host, job: FlowJob, limits: Limits) -> Result<(), ScriptError> {
    let (host, runtime) = (host.clone(), Handle::current());
    tokio::task::spawn_blocking(move || run_flow(&job, host, limits, &runtime))
        .await
        .unwrap()
}

async fn run(source: &str) -> (Host, Result<(), ScriptError>) {
    let host = Host::default();
    let result = run_with(&host, job(source), LIMITS).await;
    (host, result)
}

#[tokio::test]
async fn tests_send_requests_and_check_the_responses() {
    let (host, result) = run(r"
        interface Answer { path: string }
        test('first', async () => {
          env.set('order', 1);
          log('user', env.get('user'));
          const res = await send('Auth/Login', {
            variables: { count: 2 }, headers: { 'X-A': 'b' }, body: { a: 1 },
          });
          expect(res.status).toBe(201);
          expect(res.timeMs).toBe(7);
          expect(res.getHeader('x-path')).toBe('Auth/Login');
          expect(res.headers()).toEqual({ 'X-Path': 'Auth/Login' });
          expect(res.text()).toContain('Login');
          expect(res.json<Answer>().path).toBe('Auth/Login');
          expect(env.get('token')).toBe('from-script');
          expect(env.has('user')).toBe(false);
          env.set('late', 'x');
        });
        test('second', async () => { await send('Health', { body: 'text' }); });
    ")
    .await;
    assert_eq!(result, Ok(()));
    assert_eq!(
        host.results(),
        [("first".into(), None), ("second".into(), None)]
    );
    let sent = host.sent.lock().unwrap();
    assert_eq!(
        sent[0],
        FlowSend {
            path: "Auth/Login".into(),
            overrides: FlowOverrides {
                variables: vec![("count".into(), "2".into())],
                headers: vec![("X-A".into(), "b".into())],
                body: Some(r#"{"a":1}"#.into()),
            },
            set: vec![("order".into(), "1".into())],
        }
    );
    assert_eq!(sent[1].overrides.body.as_deref(), Some("text"));
    let tests = host.tests.lock().unwrap();
    assert_eq!(tests[0].logs, ["user alice"]);
    assert_eq!(tests[0].set, [("late".into(), "x".into())]);
}

#[tokio::test]
async fn a_failing_test_names_its_line_and_the_next_one_runs() {
    let (host, result) = run("
test('wrong', async () => {
  const res = await send('Health');
  expect(res.status).toBe(200);
});
test('not sent', async () => {
  await send('Missing');
});
test('right', () => {});")
    .await;
    assert_eq!(result, Ok(()));
    assert_eq!(
        host.results(),
        [
            (
                "wrong".into(),
                Some("expected 201 to be 200 (line 4)".into())
            ),
            (
                "not sent".into(),
                Some("no request \"Missing\" (line 7)".into())
            ),
            ("right".into(), None),
        ]
    );
}

#[tokio::test]
async fn misuse_is_reported() {
    let (host, result) = run("
test('option', async () => { await send('Health', { url: 'https://example.com' } as any); });
test('nested', () => { test('inner', () => {}); });")
    .await;
    assert_eq!(result, Ok(()));
    let failures: Vec<_> = host
        .results()
        .into_iter()
        .map(|test| test.1.unwrap())
        .collect();
    assert_eq!(
        failures,
        [
            "TypeError: send() has no option \"url\" (line 2)",
            "test() cannot be used inside another test (line 3)",
        ]
    );
    assert_eq!(host.sent.lock().unwrap().len(), 0);

    let (_, result) = run("await send('Health');").await;
    assert_eq!(
        result.unwrap_err().to_string(),
        "Error: send() can only be used inside a test (line 1)"
    );
    let (_, result) = run("log('nothing to test');").await;
    assert!(result.unwrap_err().to_string().contains("no test(…)"));
    let (_, result) = run("test('no function', 1 as any);").await;
    assert!(result.unwrap_err().to_string().contains("needs a function"));
    let (_, result) = run("test('open', () => {").await;
    assert!(matches!(result, Err(ScriptError::Syntax { .. })));
}

/// Neither the request of a script nor Postman's `pm` exist in flows, and
/// the host's functions are out of reach.
#[tokio::test]
async fn a_flow_reaches_only_its_api() {
    let (host, result) = run("
test('globals', () => {
  for (const name of ['req', 'res', 'pm', 'bru', '__send', '__finished', '__shared', 'fetch']) {
    expect(typeof (globalThis as any)[name]).toBe('undefined');
  }
});")
    .await;
    assert_eq!(result, Ok(()));
    assert_eq!(host.results(), [("globals".into(), None)]);
}

#[tokio::test]
async fn the_time_limit_counts_while_waiting_and_computing() {
    let limits = Limits {
        time: Duration::from_millis(200),
        ..LIMITS
    };
    for source in [
        "test('done', () => {}); test('hangs', async () => { await send('Slow'); });",
        "test('done', () => {}); test('loops', () => { for (;;); });",
    ] {
        let host = Host {
            hangs: Some("Slow"),
            ..Host::default()
        };
        let result = run_with(&host, job(source), limits).await;
        assert!(
            matches!(result, Err(ScriptError::TimedOut { .. })),
            "{result:?}"
        );
        // What was done before stays reported, the stopped test is not.
        assert_eq!(host.results(), [("done".into(), None)]);
    }
}

#[tokio::test]
async fn a_flow_can_be_cancelled_while_it_waits() {
    let host = Host {
        hangs: Some("Slow"),
        ..Host::default()
    };
    let job = job("test('hangs', async () => { await send('Slow'); });");
    let cancel = Arc::clone(&job.cancel);
    let (result, ()) = tokio::join!(run_with(&host, job, LIMITS), async {
        while host.sent.lock().unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        cancel.store(true, Ordering::Relaxed);
    });
    assert_eq!(result, Err(ScriptError::Cancelled));
    assert_eq!(host.results(), []);
}
