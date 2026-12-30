// The value at a place in JSON text and how scripts and filters reach it:
// for turning a value of a response into a test or a variable.

export type JsonPath = readonly (string | number)[];

export interface JsonValue {
  /** Members and elements from the root to the value. */
  path: JsonPath;
  /** The value as it is written. */
  source: string;
}

/** A value chosen in a response, with the code that uses it. */
export interface PickedValue {
  /** Where it is, for people and to copy. */
  path: string;
  /** The value as it is written. */
  source: string;
  /** A test that it stays as it is. */
  test: string;
  /** A line that keeps it as a variable. */
  variable: string;
}

const NUMBER_OR_WORD = /[^\s,\]}]+/y;
const STRING = /"(?:[^"\\]|\\.)*"/y;
const SPACE = /\s*/y;

/** Where the match of `pattern` at `at` ends (`at` itself without one). */
function end(pattern: RegExp, text: string, at: number): number {
  pattern.lastIndex = at;
  return pattern.test(text) ? pattern.lastIndex : at;
}

/** Where the value starting at `start` ends. */
function endOfValue(text: string, start: number): number {
  const first = text[start];
  if (first === '"') return end(STRING, text, start);
  if (first !== '{' && first !== '[') return end(NUMBER_OR_WORD, text, start);
  let depth = 0;
  for (let at = start; at < text.length; at += 1) {
    const char = text[at];
    if (char === '"') at = Math.max(end(STRING, text, at) - 1, at);
    else if (char === '{' || char === '[') depth += 1;
    else if (char === '}' || char === ']') {
      depth -= 1;
      if (depth === 0) return at + 1;
    }
  }
  return text.length;
}

/**
 * The innermost value of the valid JSON `text` at `offset`; a member's name
 * counts as its value. Between values it is the object or array around them.
 */
export function valueAt(text: string, offset: number): JsonValue {
  const path: (string | number)[] = [];
  let start = end(SPACE, text, 0);
  for (;;) {
    const inner = childAt(text, start, offset);
    if (!inner) return { path, source: text.slice(start, endOfValue(text, start)) };
    path.push(inner.key);
    start = inner.start;
  }
}

/** The member or element of the value at `start` that `offset` is in. */
function childAt(
  text: string,
  start: number,
  offset: number,
): { key: string | number; start: number } | null {
  const isObject = text[start] === '{';
  if (!isObject && text[start] !== '[') return null;
  let at = end(SPACE, text, start + 1);
  if (text[at] === '}' || text[at] === ']') return null;
  for (let index = 0; at <= offset && at < text.length; index += 1) {
    const from = at;
    let key: string | number = index;
    if (isObject) {
      const close = end(STRING, text, at);
      key = JSON.parse(text.slice(at, close)) as string;
      // Past the colon.
      at = end(SPACE, text, end(SPACE, text, close) + 1);
    }
    const valueEnd = endOfValue(text, at);
    if (offset >= from && offset <= valueEnd) return { key, start: at };
    const comma = end(SPACE, text, valueEnd);
    if (text[comma] !== ',') return null;
    at = end(SPACE, text, comma + 1);
  }
  return null;
}

const IDENTIFIER = /^[A-Za-z_$][\w$]*$/;

/** `text` as a string in a script. */
export function quoted(text: string): string {
  return `'${JSON.stringify(text).slice(1, -1).replaceAll('\\"', '"').replaceAll("'", "\\'")}'`;
}

/** `path` after a root, e.g. `.items[0]['odd name']` – the same in a script and in a JSONPath. */
function steps(path: JsonPath): string {
  return path
    .map((step) => {
      if (typeof step === 'number') return `[${step}]`;
      return IDENTIFIER.test(step) ? `.${step}` : `[${quoted(step)}]`;
    })
    .join('');
}

/** The JSONPath of a value, e.g. `$.items[0].id`. */
export function jsonPathOf(path: JsonPath): string {
  return `$${steps(path)}`;
}

/** A test that the value is what it is now; of an object or array only its kind. */
export function testFor({ path, source }: JsonValue): string {
  const actual = `res.json()${steps(path)}`;
  let check: string;
  if (source.startsWith('{')) check = `expect(typeof ${actual}).toBe('object');`;
  else if (source.startsWith('[')) check = `expect(Array.isArray(${actual})).toBe(true);`;
  else if (source.startsWith('"')) {
    check = `expect(${actual}).toBe(${quoted(JSON.parse(source) as string)});`;
  } else check = `expect(${actual}).toBe(${source});`;
  return `test(${quoted(jsonPathOf(path))}, () => {\n  ${check}\n});`;
}

/** What the variable for a value is called: the innermost member's name. */
export function variableNameOf(path: JsonPath): string {
  const name = path.filter((step) => typeof step === 'string').at(-1);
  return name === undefined ? 'value' : name.trim() || 'value';
}

/** A line that keeps the value as a variable; objects, arrays and `null` as JSON. */
export function variableFor({ path, source }: JsonValue): string {
  const value = `res.json()${steps(path)}`;
  const isJson = /^[{[n]/.test(source);
  const kept = isJson ? `JSON.stringify(${value})` : value;
  return `env.set(${quoted(variableNameOf(path))}, ${kept});`;
}

/** The value of the valid JSON `text` at `offset`. */
export function jsonValueAt(text: string, offset: number): PickedValue {
  const value = valueAt(text, offset);
  return {
    path: jsonPathOf(value.path),
    source: value.source,
    test: testFor(value),
    variable: variableFor(value),
  };
}

/** `script` with `code` at its end; unchanged if it is in there already. */
export function withCode(script: string, code: string): string {
  if (script.includes(code)) return script;
  const before = script.trimEnd();
  return before === '' ? `${code}\n` : `${before}\n${code}\n`;
}
