// What flows can use besides `env`, `log`, `console` and `expect` of
// `script-api.d.ts`; `flow.js` implements it. `req` and `res` do not exist
// in flows: `send` returns the response.

/** What to change about a saved request, for this sending only. */
interface SendOverrides {
  /** Variables for this request, stronger than all others. */
  variables?: Record<string, string | number | boolean>;
  /** Headers, replacing those of the same name. */
  headers?: Record<string, string>;
  /** The body: text, or a value that is sent as JSON. */
  body?: unknown;
}

/**
 * Sends a saved request of the collection with its scripts and returns the
 * response. `path` names its folders and the request, e.g. `"Auth/Login"`.
 * Fails if the request cannot be sent or one of its scripts fails; an error
 * status such as 404 is a normal response.
 */
declare function send(path: string, overrides?: SendOverrides): Promise<ScriptResponse>;

/**
 * A test of the flow. Tests run one after another in the order of the file;
 * a failing one does not stop the next.
 */
declare function test(name: string, run: () => unknown): void;
