// Implements what `api/flow-api.d.ts` adds for flows: `test` and `send`.
// Runs after `prelude.js`, which hands over its helpers in `__shared`. The
// host gives `__send` (sends a request of the collection and waits for the
// response), `__dataFile` (reads rows), `__finished` (takes the result of a
// test) and the settings of the run in `__flow`.
(() => {
  const { define, logs, headerApi, messageOf, variables, set } = globalThis.__shared;
  const hostSend = globalThis.__send;
  const hostFinished = globalThis.__finished;
  const hostDataFile = globalThis.__dataFile;
  const { retries: defaultRetries } = globalThis.__flow;
  delete globalThis.__shared;
  delete globalThis.__send;
  delete globalThis.__finished;
  delete globalThis.__dataFile;
  delete globalThis.__flow;

  /** Empties a list and returns what was in it. */
  const take = (list) => list.splice(0);
  const pairs = (object) =>
    Object.entries(object ?? {}).map(([name, value]) => [name, String(value)]);

  const tests = [];
  let running = false;

  const MAX_RETRIES = 10;
  const retriesOf = (options) => {
    const unknown = Object.keys(options).find((name) => name !== 'retries');
    if (unknown !== undefined) throw new TypeError(`test() has no option "${unknown}"`);
    const { retries = defaultRetries } = options;
    if (!Number.isInteger(retries) || retries < 0 || retries > MAX_RETRIES) {
      throw new RangeError(`retries must be a whole number from 0 to ${MAX_RETRIES}`);
    }
    return retries;
  };

  /** `test(name, run)` or `test(name, options, run)`. */
  const test = (name, ...rest) => {
    const run = rest.pop();
    if (running) throw new Error('test() cannot be used inside another test');
    if (typeof run !== 'function') throw new TypeError('test() needs a function');
    tests.push({ name: String(name), retries: retriesOf(rest[0] ?? {}), run });
  };

  /** The name of the test for one row: `$column` or `%s` is its value. */
  const rowName = (name, row, index) => {
    const isObject = typeof row === 'object' && row !== null;
    const filled = name.replace(/%s|\$([\p{L}_][\p{L}\p{N}_]*)/gu, (text, column) => {
      if (column === undefined) return show(row);
      return isObject && Object.hasOwn(row, column) ? show(row[column]) : text;
    });
    // Without a value in it, the names of the rows would be the same.
    return filled === name ? `${name} (${index + 1})` : filled;
  };
  const show = (value) => (typeof value === 'string' ? value : (JSON.stringify(value) ?? String(value)));

  test.each = (rows) => {
    if (!Array.isArray(rows)) throw new TypeError('test.each() needs a list of rows');
    if (rows.length === 0) throw new Error('test.each() got no rows');
    return (name, ...rest) => {
      const run = rest.pop();
      if (typeof run !== 'function') throw new TypeError('test.each() needs a function');
      rows.forEach((row, index) => {
        test(rowName(String(name), row, index), ...rest, () => run(row));
      });
    };
  };
  define('test', Object.freeze(test));

  define('dataFile', (name) => {
    const { error, rows } = JSON.parse(hostDataFile(String(name)));
    if (error !== undefined) throw new Error(error);
    return rows.map((row) => Object.fromEntries(row));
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

  /** Runs a test once; why it failed, or `null`. */
  const attempt = async (run) => {
    running = true;
    try {
      await run();
      return null;
    } catch (error) {
      return { message: messageOf(error), stack: error?.stack ?? '' };
    } finally {
      running = false;
    }
  };

  /** Runs the tests one after another; the host calls it after the file. */
  define('__run', async () => {
    if (tests.length === 0) throw new Error('the flow has no test(…)');
    for (const { name, retries, run } of tests) {
      const start = Date.now();
      // Why earlier attempts failed; the last one decides.
      const retried = [];
      let failure = await attempt(run);
      while (failure !== null && retried.length < retries) {
        retried.push(failure);
        failure = await attempt(run);
      }
      hostFinished(
        JSON.stringify({
          name,
          failure,
          retried,
          logs: take(logs),
          set: take(set),
          elapsedMs: Date.now() - start,
        }),
      );
    }
  });
})();
