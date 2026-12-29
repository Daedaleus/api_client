// Filter expressions of a JSONPath (RFC 9535), without `eval`:
//
//   @.price > 10          compare (== != < <= > >=) with a literal or a path
//   @.isbn                the member exists (whatever its value)
//   a && b  a || b  !a    combine, with parentheses
//   length(@.tags) > 1    length of a text, list or object
//   count(@..id) == 2     how many values a path selects
//   match(@.name, 'T.*')  the whole text matches a regular expression
//   search(@.name, 'ea')  a part of it does
//   value(@..color)       the only value a path selects
//
// `@` is the element being checked, `$` the whole document.

import { JsonPathError } from './jsonpath-error';

/** Whether `current` passes, in the document `root`. */
export type Filter = (current: unknown, root: unknown) => boolean;

/** A path inside the filter: the values it selects from `start`. */
interface Query {
  select: (start: unknown, root: unknown) => unknown[];
  /** Selects at most one value, so it can be compared. */
  singular: boolean;
}

/** Reads a path after its `@` or `$` from the start of `text`. */
export type ReadPath = (text: string) => Query & { length: number };

/** No value: a path that selects nothing, or a function without a result. */
const NOTHING = Symbol('nothing');

/** A value to compare. */
type Operand = (current: unknown, root: unknown) => unknown;

/** What the parser has read: a test, a value or a path (both, until used). */
type Expression =
  | { kind: 'test'; test: Filter }
  | { kind: 'value'; value: Operand; literal?: unknown }
  | { kind: 'path'; nodes: (current: unknown, root: unknown) => unknown[]; singular: boolean };

const COMPARISONS = ['==', '!=', '<=', '>=', '<', '>'] as const;
type Comparison = (typeof COMPARISONS)[number];

const LITERALS: Record<string, unknown> = { true: true, false: false, null: null };

/** Parses `text`, the part after `?`. */
export function parseFilter(text: string, readPath: ReadPath): Filter {
  return new Parser(text, readPath).whole();
}

class Parser {
  #at = 0;

  constructor(
    readonly text: string,
    readonly readPath: ReadPath,
  ) {}

  whole(): Filter {
    const test = this.#test(this.#or());
    if (!this.#atEnd()) this.#fail();
    return test;
  }

  #or(): Expression {
    let left = this.#and();
    while (this.#take('||')) {
      const [a, b] = [this.#test(left), this.#test(this.#and())];
      left = { kind: 'test', test: (current, root) => a(current, root) || b(current, root) };
    }
    return left;
  }

  #and(): Expression {
    let left = this.#not();
    while (this.#take('&&')) {
      const [a, b] = [this.#test(left), this.#test(this.#not())];
      left = { kind: 'test', test: (current, root) => a(current, root) && b(current, root) };
    }
    return left;
  }

  #not(): Expression {
    if (!this.#rest().startsWith('!=') && this.#take('!')) {
      const negated = this.#test(this.#not());
      return { kind: 'test', test: (current, root) => !negated(current, root) };
    }
    return this.#comparison();
  }

  #comparison(): Expression {
    const left = this.#primary();
    const operator = COMPARISONS.find((candidate) => this.#take(candidate));
    if (!operator) return left;
    const a = this.#operand(left);
    const b = this.#operand(this.#primary());
    return {
      kind: 'test',
      test: (current, root) => compare(a(current, root), operator, b(current, root)),
    };
  }

  #primary(): Expression {
    if (this.#take('(')) {
      const inner = this.#or();
      if (!this.#take(')')) this.#fail();
      return inner;
    }
    const rest = this.#rest();
    if (rest.startsWith('@') || rest.startsWith('$')) return this.#path(rest);
    const quoted = /^'(?:[^'\\]|\\.)*'|^"(?:[^"\\]|\\.)*"/s.exec(rest)?.[0];
    if (quoted) {
      this.#at += quoted.length;
      return literal(unquote(quoted));
    }
    const number = /^-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/.exec(rest)?.[0];
    if (number) {
      this.#at += number.length;
      return literal(Number(number));
    }
    const word = /^[a-z]+/.exec(rest)?.[0];
    if (!word) return this.#fail();
    this.#at += word.length;
    if (Object.hasOwn(LITERALS, word)) return literal(LITERALS[word]);
    return this.#call(word);
  }

  #path(rest: string): Expression {
    const fromRoot = rest.startsWith('$');
    const query = this.readPath(rest.slice(1));
    this.#at += 1 + query.length;
    return {
      kind: 'path',
      nodes: (current, root) => query.select(fromRoot ? root : current, root),
      singular: query.singular,
    };
  }

  #call(name: string): Expression {
    if (!this.#take('(')) this.#fail();
    const args = [this.#or()];
    while (this.#take(',')) args.push(this.#or());
    if (!this.#take(')')) this.#fail();
    const [first, second] = args as [Expression, Expression | undefined];
    if (args.length !== (name === 'match' || name === 'search' ? 2 : 1)) this.#fail();
    switch (name) {
      case 'length': {
        const value = this.#operand(first);
        return { kind: 'value', value: (current, root) => lengthOf(value(current, root)) };
      }
      case 'count': {
        const nodes = this.#nodes(first);
        return { kind: 'value', value: (current, root) => nodes(current, root).length };
      }
      case 'value': {
        const nodes = this.#nodes(first);
        return { kind: 'value', value: (current, root) => only(nodes(current, root)) };
      }
      case 'match':
      case 'search':
        return this.#pattern(first, second!, name === 'match');
      default:
        return this.#fail();
    }
  }

  #pattern(subject: Expression, pattern: Expression, whole: boolean): Expression {
    // A pattern that cannot work is an error, not an empty result.
    if (pattern.kind === 'value' && 'literal' in pattern && !regex(pattern.literal, whole)) {
      this.#fail();
    }
    const [text, source] = [this.#operand(subject), this.#operand(pattern)];
    return {
      kind: 'test',
      test: (current, root) => {
        const value = text(current, root);
        return (
          typeof value === 'string' && (regex(source(current, root), whole)?.test(value) ?? false)
        );
      },
    };
  }

  /** `expression` as a condition: a path holds if it selects anything. */
  #test(expression: Expression): Filter {
    if (expression.kind === 'test') return expression.test;
    if (expression.kind === 'value') return this.#fail();
    return (current, root) => expression.nodes(current, root).length > 0;
  }

  /** `expression` as a value to compare. */
  #operand(expression: Expression): Operand {
    if (expression.kind === 'value') return expression.value;
    if (expression.kind === 'test' || !expression.singular) return this.#fail();
    return (current, root) => only(expression.nodes(current, root));
  }

  #nodes(expression: Expression): (current: unknown, root: unknown) => unknown[] {
    return expression.kind === 'path' ? expression.nodes : this.#fail();
  }

  #rest(): string {
    while (/\s/.test(this.text[this.#at] ?? '')) this.#at += 1;
    return this.text.slice(this.#at);
  }

  #atEnd(): boolean {
    return this.#rest() === '';
  }

  #take(token: string): boolean {
    if (!this.#rest().startsWith(token)) return false;
    this.#at += token.length;
    return true;
  }

  #fail(): never {
    throw new JsonPathError('jsonpath.filter', { filter: this.text.trim() });
  }
}

function literal(value: unknown): Expression {
  return { kind: 'value', value: () => value, literal: value };
}

/** The text of a quoted literal, with JSON's escapes. */
export function unquote(quoted: string): string {
  const escapes: Record<string, string> = { b: '\b', f: '\f', n: '\n', r: '\r', t: '\t' };
  return quoted
    .slice(1, -1)
    .replace(/\\(?:u([0-9a-fA-F]{4})|(.))/gs, (_, code: string | undefined, char: string) =>
      code ? String.fromCharCode(Number.parseInt(code, 16)) : (escapes[char] ?? char),
    );
}

function only(nodes: unknown[]): unknown {
  return nodes.length === 1 ? nodes[0] : NOTHING;
}

function lengthOf(value: unknown): unknown {
  if (typeof value === 'string') return [...value].length;
  if (Array.isArray(value)) return value.length;
  if (typeof value === 'object' && value !== null) return Object.keys(value).length;
  return NOTHING;
}

function regex(pattern: unknown, whole: boolean): RegExp | null {
  if (typeof pattern !== 'string') return null;
  try {
    return new RegExp(whole ? `^(?:${pattern})$` : pattern, 'u');
  } catch {
    return null;
  }
}

function compare(a: unknown, operator: Comparison, b: unknown): boolean {
  switch (operator) {
    case '==':
      return equal(a, b);
    case '!=':
      return !equal(a, b);
    case '<':
      return less(a, b);
    case '>':
      return less(b, a);
    case '<=':
      return less(a, b) || equal(a, b);
    case '>=':
      return less(b, a) || equal(a, b);
  }
}

/** Only numbers and texts have an order, and only among themselves. */
function less(a: unknown, b: unknown): boolean {
  if (typeof a === 'number' && typeof b === 'number') return a < b;
  return typeof a === 'string' && typeof b === 'string' && a < b;
}

function equal(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (Array.isArray(a) && Array.isArray(b)) {
    return a.length === b.length && a.every((value, index) => equal(value, b[index]));
  }
  if (!isPlain(a) || !isPlain(b)) return false;
  const names = Object.keys(a);
  return (
    names.length === Object.keys(b).length &&
    names.every((name) => Object.hasOwn(b, name) && equal(a[name], b[name]))
  );
}

function isPlain(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}
