// What flows can use besides `shared-api.d.ts`; `flow.js` implements it. `req` and `res` do not exist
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
 * Groups a part of a test under a name in the results and returns what `run`
 * returns: `const token = await step('signs in', async () => { … })`.
 */
declare function step<T>(name: string, run: () => T | Promise<T>): Promise<T>;

interface TestOptions {
  /** How often to run the test again if it fails (0 to 10). The last attempt decides. */
  retries?: number;
}

interface Test {
  /**
   * A test of the flow. Tests run one after another in the order of the file;
   * a failing one does not stop the next.
   */
  (name: string, run: () => unknown): void;
  (name: string, options: TestOptions, run: () => unknown): void;
  /**
   * One test per row: `test.each(rows)('creates $name', async (row) => { … })`.
   * In the name, `$column` stands for a value of the row and `%s` for the row.
   */
  each<Row>(rows: readonly Row[]): {
    (name: string, run: (row: Row) => unknown): void;
    (name: string, options: TestOptions, run: (row: Row) => unknown): void;
  };
}
declare const test: Test;

/**
 * The rows of a CSV or JSON file next to the flow, e.g. `"users.csv"`. The
 * first line of a CSV file names the columns. All values are text.
 */
declare function dataFile(name: string): Record<string, string>[];
