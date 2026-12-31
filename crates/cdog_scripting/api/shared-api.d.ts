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
  /** The root element of an XML body, e.g. the envelope of a SOAP answer; throws if it is not XML. */
  xml(): XmlElement;
}

/**
 * An element of an XML body. Names are given without namespace prefix, so `Body` finds `soap:Body`.
 *
 * Paths name elements from here on (`"Order/price"`), or from the top of the document if they start
 * with a slash (`"/Envelope/Body/Order"`). `//price` finds it anywhere, `*` stands for any name and
 * `item[2]` for the second `item`.
 */
interface XmlElement {
  /** Its name without prefix. */
  readonly name: string;
  /** All text in it, including that of the elements in it. */
  readonly text: string;
  /** The elements directly in it. */
  readonly children: XmlElement[];
  /** An attribute's value, or `undefined`. */
  attribute(name: string): string | undefined;
  /** The first element at a path, or `undefined`. */
  find(path: string): XmlElement | undefined;
  /** All elements at a path. */
  findAll(path: string): XmlElement[];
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

/** Time and random values – the same as `{{$now}}`, `{{$uuid}}` … in a request. */
interface ScriptValues {
  /**
   * The current date and time, e.g. `"2026-12-31T14:05:05"`. In `how`, separated by spaces:
   *
   * - shifts: `+2h`, `-1d` (`s`, `m`, `h`, `d`, `w`, `mo` for months, `y`)
   * - a time zone: `utc`, `Europe/Berlin` … (else the computer's)
   * - a format: `iso` (with the distance to UTC) or a pattern in single quotes
   *
   * @example cdog.now("+2h utc 'dd.MM.yyyy HH:mm'")
   */
  now(how?: string): string;
  /** Today's date, e.g. `"2026-12-31"`; with a pattern that has a time, midnight. `how` as for `now`. */
  today(how?: string): string;
  /** A random UUID. */
  uuid(): string;
  /** A random whole number from `min` (0) to `max` (1000), both included. */
  randomInt(min?: number, max?: number): number;
  /** Random lower-case letters and digits, 16 if no `length` is given. */
  randomString(length?: number): string;
  /** A random address at `example.com`. */
  randomEmail(): string;
}

declare const cdog: ScriptValues;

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
