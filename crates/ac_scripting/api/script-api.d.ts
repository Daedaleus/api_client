// What request scripts can use besides `shared-api.d.ts`; `prelude.js`
// implements it.

/** The request. Before sending it can be changed; after the response it is the request as sent. */
interface ScriptRequest {
  /** Method, e.g. `"POST"`. */
  method: string;
  /** URL – before sending as entered, with `{{variables}}`. */
  url: string;
  /** The body if it is JSON or text, else `null` (other bodies cannot be read or replaced). */
  body: string | null;
  /** A header's value (name compared case-insensitively), or `undefined`. */
  getHeader(name: string): string | undefined;
  /** Sets a header, replacing one of the same name. */
  setHeader(name: string, value: string): void;
  /** Removes all headers of that name. */
  removeHeader(name: string): void;
  /** All headers, by name. */
  headers(): Record<string, string>;
}

declare const req: ScriptRequest;
/** Only defined in the script after the response. */
declare const res: ScriptResponse;

/**
 * A named test: runs `check` and records whether it passed. A failing
 * `expect` inside fails only this test; the script goes on.
 */
declare function test(name: string, check: () => unknown): void;
