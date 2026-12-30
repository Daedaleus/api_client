use std::sync::Mutex;
use std::sync::atomic::Ordering;

use cdog_app::ports::ScriptResponse;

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

    fn data_file(&self, name: &str) -> Result<Vec<FlowRow>, String> {
        if name != "users.csv" {
            return Err(format!("no file {name}"));
        }
        let row = |user: &str| vec![("user".into(), user.into()), ("age".into(), "7".into())];
        Ok(vec![row("ada"), row("bob")])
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
        retries: 0,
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
    assert_eq!(
        tests[0].timeline[0].event,
        FlowEvent::Log {
            text: "user alice".into()
        }
    );
    assert_eq!(tests[0].timeline[1].event, FlowEvent::Request);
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

#[tokio::test]
async fn a_test_runs_for_every_row() {
    let (host, result) = run("
const users = dataFile('users.csv');
test.each(users)('greets $user of $age, $nobody', (row) => {
  expect(Object.keys(row)).toEqual(['user', 'age']);
  expect(row.user).toBe('ada');
});
test.each([1, 'two'])('takes %s', () => {});
test.each([{ a: { b: 1 } }, null])('no value', () => {});
test.each([{ a: { b: 1 } }])('is $a', { retries: 1 }, () => {});")
    .await;
    assert_eq!(result, Ok(()));
    let failed = "expected \"bob\" to be \"ada\" (line 5)".to_owned();
    assert_eq!(
        host.results(),
        [
            ("greets ada of 7, $nobody".into(), None),
            ("greets bob of 7, $nobody".into(), Some(failed)),
            ("takes 1".into(), None),
            ("takes two".into(), None),
            ("no value (1)".into(), None),
            ("no value (2)".into(), None),
            (r#"is {"b":1}"#.into(), None),
        ]
    );
}

#[tokio::test]
async fn failing_tests_run_again_as_often_as_allowed() {
    let source = "
let count = 0;
test('second time', { retries: 3 }, () => { count += 1; expect(count).toBe(2); });
test('never', () => { throw new Error('no'); });
test('not again', { retries: 0 }, () => { throw new Error('no'); });";
    let host = Host::default();
    let job = FlowJob {
        retries: 1,
        ..job(source)
    };
    assert_eq!(run_with(&host, job, LIMITS).await, Ok(()));
    let tests = host.tests.lock().unwrap();
    assert_eq!(tests[0].failure, None);
    assert_eq!(tests[0].retried, ["expected 1 to be 2 (line 3)"]);
    assert_eq!(tests[1].failure.as_deref(), Some("no (line 4)"));
    assert_eq!(tests[1].retried, ["no (line 4)"]);
    assert_eq!(tests[2].retried, [] as [String; 0]);
}

#[tokio::test]
async fn the_timeline_tells_what_happened_in_order() {
    let host = Host::default();
    let job = FlowJob {
        retries: 1,
        ..job("
log('before');
test('a', async () => {
  const path = await step('sends', async () => {
    const res = await send('Health');
    await step('checks', () => { expect(res.status).toBe(201); });
    return res.json<{ path: string }>().path;
  });
  expect(path).not.toBe('Health');
});
test('b', async () => {
  for (let i = 0; i < 600; i += 1) expect(i).toBe(i);
  try { expect('x'.repeat(500)).toBe(''); } catch {}
});
test('c', async () => { await step('no function', 1 as any); });")
    };
    assert_eq!(run_with(&host, job, LIMITS).await, Ok(()));
    let tests = host.tests.lock().unwrap();
    let told = |test: &FlowTest| -> Vec<(u32, String)> {
        let event = |event: &FlowEvent| match event {
            FlowEvent::Step { name, failure } => format!("{name} {failure:?}"),
            FlowEvent::Request => "request".into(),
            FlowEvent::Check { text, passed } => format!("{passed}: {text}"),
            FlowEvent::Log { text } => text.clone(),
            FlowEvent::Retry { attempt } => format!("attempt {attempt}"),
        };
        test.timeline
            .iter()
            .map(|entry| (entry.depth, event(&entry.event)))
            .collect()
    };
    let attempt = [
        (0, "sends None".into()),
        (1, "request".into()),
        (1, "checks None".into()),
        (2, "true: expected 201 to be 201".into()),
        (0, "false: expected \"Health\" not to be \"Health\"".into()),
    ];
    let mut expected = vec![(0, "before".to_owned())];
    expected.extend(attempt.clone());
    expected.push((0, "attempt 2".into()));
    expected.extend(attempt);
    assert_eq!(told(&tests[0]), expected);
    // Checks are capped, but a failed one is always there, shortened.
    let many = told(&tests[1]);
    assert_eq!(many.len(), 501);
    assert!(many[500].1.starts_with("false: ") && many[500].1.ends_with('…'));
    assert!(
        tests[2]
            .failure
            .as_ref()
            .unwrap()
            .contains("needs a function")
    );
}

#[tokio::test]
async fn a_failed_step_names_its_line() {
    let (host, _) = run("test('a', async () => {
  await step('breaks', () => { throw new Error('no'); });
});")
    .await;
    let tests = host.tests.lock().unwrap();
    assert_eq!(
        tests[0].timeline[0].event,
        FlowEvent::Step {
            name: "breaks".into(),
            failure: Some("no (line 2)".into()),
        }
    );
    assert_eq!(tests[0].failure.as_deref(), Some("no (line 2)"));
}

#[tokio::test]
async fn wrong_rows_and_options_are_reported() {
    for (source, message) in [
        ("test.each([])('a', () => {});", "got no rows"),
        (
            "test.each({} as any)('a', () => {});",
            "needs a list of rows",
        ),
        ("test.each([1])('a', 1 as any);", "needs a function"),
        ("dataFile('other.csv');", "no file other.csv (line 1)"),
        ("test('a', { retries: 11 }, () => {});", "from 0 to 10"),
        (
            "test('a', { retry: 1 } as any, () => {});",
            "no option \"retry\"",
        ),
    ] {
        let (_, result) = run(source).await;
        let error = result.unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}

/// Neither the request of a script nor Postman's `pm` exist in flows, and
/// the host's functions are out of reach.
#[tokio::test]
async fn a_flow_reaches_only_its_api() {
    let (host, result) = run("
test('globals', () => {
  for (const name of ['req', 'res', 'pm', 'bru', '__send', '__finished', '__shared', '__flow', '__dataFile', 'fetch']) {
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
