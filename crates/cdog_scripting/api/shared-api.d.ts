// What request scripts and flows have in common. `prelude.js` implements it.
// Together with `script-api.d.ts` or `flow-api.d.ts` it is the single
// description of what they can use: the checker and completion read it.
// Nothing else is available – no `fetch`, timers, files or Node.js modules.

/** A response. */
interface ScriptResponse {
  /** Status code, e.g. `200`. */
  status: number;
  /** Time until the whole response was read, in milliseconds. */
  timeMs: number;
  /** A header's value (name compared case-insensitively), or `undefined`. */
  getHeader(name: string): string | undefined;
  /** All headers, by name. */
  headers(): Record<string, string>;
  /** The body as text. */
  text(): string;
  /** The body parsed as JSON; throws if it is not JSON. */
  json<T = any>(): T;
}

/** Variables: every variable that applies to the request, and the ones scripts set. */
interface ScriptVariables {
  /** A variable's value, or `undefined`. */
  get(name: string): string | undefined;
  /** Whether a variable exists. */
  has(name: string): boolean;
  /**
   * Sets a variable for this and later requests of the collection. It is the
   * strongest of all, kept in memory until the collection is closed, and never
   * written to disk.
   */
  set(name: string, value: string | number | boolean): void;
}

declare const env: ScriptVariables;

/** Writes a line to the script log; values other than strings as JSON. */
declare function log(...values: unknown[]): void;

/** `console.log` and friends write to the script log too. */
declare const console: {
  log(...values: unknown[]): void;
  info(...values: unknown[]): void;
  warn(...values: unknown[]): void;
  error(...values: unknown[]): void;
  debug(...values: unknown[]): void;
};

/** Checks for `expect(actual)`; `.not` turns each one around. */
interface Matchers {
  /** Same value (`Object.is`). */
  toBe(expected: unknown): void;
  /** Same content, compared deeply (objects and arrays). */
  toEqual(expected: unknown): void;
  toBeTruthy(): void;
  toBeFalsy(): void;
  toBeDefined(): void;
  toBeUndefined(): void;
  toBeNull(): void;
  toBeGreaterThan(expected: number): void;
  toBeGreaterThanOrEqual(expected: number): void;
  toBeLessThan(expected: number): void;
  toBeLessThanOrEqual(expected: number): void;
  /** A string or array containing `expected`. */
  toContain(expected: unknown): void;
  /** A string matching a regular expression or containing a text. */
  toMatch(expected: RegExp | string): void;
  toHaveLength(expected: number): void;
  /** An object with this property (path like `"user.id"`), optionally with this value. */
  toHaveProperty(path: string | string[], value?: unknown): void;
}

/** Starts a check of `actual`, e.g. `expect(res.status).toBe(200)`. */
declare function expect(actual: unknown): Matchers & { not: Matchers };
