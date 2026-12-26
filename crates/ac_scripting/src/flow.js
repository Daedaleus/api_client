// Implements what `api/flow-api.d.ts` adds for flows: `test` and `send`.
// Runs after `prelude.js`, which hands over its helpers in `__shared`. The
// host gives two functions: `__send` (sends a request of the collection and
// waits for the response) and `__finished` (takes the result of a test).
(() => {
  const { define, logs, headerApi, messageOf, variables, set } = globalThis.__shared;
  const hostSend = globalThis.__send;
  const hostFinished = globalThis.__finished;
  delete globalThis.__shared;
  delete globalThis.__send;
  delete globalThis.__finished;

  /** Empties a list and returns what was in it. */
  const take = (list) => list.splice(0);
  const pairs = (object) =>
    Object.entries(object ?? {}).map(([name, value]) => [name, String(value)]);

  const tests = [];
  let running = false;

  define('test', (name, run) => {
    if (running) throw new Error('test() cannot be used inside another test');
    if (typeof run !== 'function') throw new TypeError('test() needs a function');
    tests.push({ name: String(name), run });
  });

  const OPTIONS = ['variables', 'headers', 'body'];
  define('send', async (path, overrides = {}) => {
    if (!running) throw new Error('send() can only be used inside a test');
    const unknown = Object.keys(overrides).find((name) => !OPTIONS.includes(name));
    if (unknown !== undefined) throw new TypeError(`send() has no option "${unknown}"`);
    const { body } = overrides;
    const reply = JSON.parse(
      hostSend(
        JSON.stringify({
          path: String(path),
          variables: pairs(overrides.variables),
          headers: pairs(overrides.headers),
          body: body === undefined || typeof body === 'string' ? body : JSON.stringify(body),
          set: take(set),
        }),
      ),
    );
    if (reply.error !== undefined) throw new Error(reply.error);
    variables.clear();
    for (const [name, value] of reply.variables) variables.set(name, value);
    const { response } = reply;
    return {
      status: response.status,
      timeMs: response.timeMs,
      ...headerApi(response.headers),
      text: () => response.body,
      json: () => JSON.parse(response.body),
    };
  });

  /** Runs the tests one after another; the host calls it after the file. */
  define('__run', async () => {
    if (tests.length === 0) throw new Error('the flow has no test(…)');
    for (const { name, run } of tests) {
      const start = Date.now();
      let failure = null;
      running = true;
      try {
        await run();
      } catch (error) {
        failure = { message: messageOf(error), stack: error?.stack ?? '' };
      }
      running = false;
      hostFinished(
        JSON.stringify({
          name,
          failure,
          logs: take(logs),
          set: take(set),
          elapsedMs: Date.now() - start,
        }),
      );
    }
  });
})();
