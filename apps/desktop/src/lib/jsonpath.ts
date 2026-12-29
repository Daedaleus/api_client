// A JSONPath subset to narrow down JSON responses, without `eval`:
//
//   $                 the whole document
//   .name  ['name']   a member ("name" with quotes too)
//   [0]  [-1]         an element (negative counts from the end)
//   [*]  .*           all members or elements
//   ..name  ..*       a member at any depth / everything below
//   [1:3]  [::2]      a slice (start, end, step)
//   [0,2]  ['a','b']  several
//   [?(@.x > 1)]      the members or elements a filter accepts
//                     (see `jsonpath-filter.ts`)

import { JsonPathError } from './jsonpath-error';
import { parseFilter, unquote, type Filter } from './jsonpath-filter';

export { JsonPathError };

type Selector =
  | { kind: 'member'; name: string }
  | { kind: 'index'; index: number }
  | { kind: 'all' }
  | { kind: 'slice'; start: number | null; end: number | null; step: number | null }
  | { kind: 'filter'; matches: Filter }
  | { kind: 'union'; selectors: Selector[] };

interface Step {
  /** `..`: also every member/element below. */
  deep: boolean;
  selector: Selector;
}

/** The values `path` selects in `document`, in document order. */
export function queryJson(document: unknown, path: string): unknown[] {
  const text = path.trim();
  if (!text.startsWith('$')) throw new JsonPathError('jsonpath.start');
  return follow(parse(text, 1).steps, document, document);
}

/** The values `steps` lead to from `start` in the document `root`. */
function follow(steps: Step[], start: unknown, root: unknown): unknown[] {
  let current: unknown[] = [start];
  for (const step of steps) {
    const sources = step.deep ? current.flatMap(descendants) : current;
    current = sources.flatMap((value) => select(value, step.selector, root));
  }
  return current;
}

/** Characters that end a name; inside a filter operators do as well. */
const NAME = /^[^.[\]\s]+/;
const NAME_IN_FILTER = /^[^.[\]\s()<>=!&|,]+/;

/**
 * Reads steps from `at` on. The path of a filter (`embedded`) ends where no
 * further step follows, any other one with the text.
 */
function parse(path: string, start: number, embedded = false): { steps: Step[]; end: number } {
  const steps: Step[] = [];
  let at = start;
  while (at < path.length) {
    if (embedded && path[at] !== '.' && path[at] !== '[') break;
    let deep = false;
    if (path.startsWith('..', at)) {
      deep = true;
      at += 2;
    } else if (path[at] === '.') {
      at += 1;
    } else if (path[at] !== '[') {
      throw new JsonPathError('jsonpath.unexpected', { at: String(at + 1) });
    }
    if (path[at] === '[') {
      const close = closingBracket(path, at);
      steps.push({ deep, selector: bracket(path.slice(at + 1, close), at) });
      at = close + 1;
    } else if (path[at] === '*') {
      steps.push({ deep, selector: { kind: 'all' } });
      at += 1;
    } else {
      const name = (embedded ? NAME_IN_FILTER : NAME).exec(path.slice(at))?.[0];
      if (!name) throw new JsonPathError('jsonpath.unexpected', { at: String(at + 1) });
      steps.push({ deep, selector: { kind: 'member', name } });
      at += name.length;
    }
  }
  return { steps, end: at };
}

/** A path inside a filter, after its `@` or `$`. */
function readPath(text: string) {
  const { steps, end } = parse(text, 0, true);
  return {
    select: (start: unknown, root: unknown) => follow(steps, start, root),
    singular: steps.every(
      ({ deep, selector }) => !deep && (selector.kind === 'member' || selector.kind === 'index'),
    ),
    length: end,
  };
}

/** Index of the `]` that closes the `[` at `open` (quotes and nested brackets respected). */
function closingBracket(path: string, open: number): number {
  let quote: string | null = null;
  let depth = 0;
  for (let at = open + 1; at < path.length; at += 1) {
    const char = path[at];
    if (quote) {
      if (char === '\\') at += 1;
      else if (char === quote) quote = null;
    } else if (char === "'" || char === '"') {
      quote = char;
    } else if (char === '[') {
      depth += 1;
    } else if (char === ']') {
      if (depth === 0) return at;
      depth -= 1;
    }
  }
  throw new JsonPathError('jsonpath.unclosed', { at: String(open + 1) });
}

function bracket(content: string, open: number): Selector {
  const parts = splitTopLevel(content).map((part) => part.trim());
  if (parts.length > 1) {
    return { kind: 'union', selectors: parts.map((part) => single(part, open)) };
  }
  return single(parts[0] ?? '', open);
}

function single(part: string, open: number): Selector {
  if (part === '*') return { kind: 'all' };
  if (part.startsWith('?'))
    return { kind: 'filter', matches: parseFilter(part.slice(1), readPath) };
  if (/^(['"]).*\1$/s.test(part)) return { kind: 'member', name: unquote(part) };
  if (/^-?\d+$/.test(part)) return { kind: 'index', index: Number(part) };
  const slice = /^(-?\d*):(-?\d*)(?::(-?\d*))?$/.exec(part);
  if (slice) {
    const number = (text: string | undefined) => (text ? Number(text) : null);
    return {
      kind: 'slice',
      start: number(slice[1]),
      end: number(slice[2]),
      step: number(slice[3]),
    };
  }
  throw new JsonPathError('jsonpath.selector', { selector: part, at: String(open + 1) });
}

/** Splits at commas outside quotes, brackets and parentheses. */
function splitTopLevel(content: string): string[] {
  const parts: string[] = [];
  let quote: string | null = null;
  let current = '';
  let depth = 0;
  for (let at = 0; at < content.length; at += 1) {
    const char = content[at]!;
    if (quote) {
      if (char === '\\') {
        current += char + (content[at + 1] ?? '');
        at += 1;
        continue;
      }
      if (char === quote) quote = null;
    } else if (char === "'" || char === '"') {
      quote = char;
    } else if (char === '[' || char === '(') {
      depth += 1;
    } else if (char === ']' || char === ')') {
      depth -= 1;
    } else if (char === ',' && depth === 0) {
      parts.push(current);
      current = '';
      continue;
    }
    current += char;
  }
  parts.push(current);
  return parts;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function children(value: unknown): unknown[] {
  if (Array.isArray(value)) return value;
  if (isObject(value)) return Object.values(value);
  return [];
}

/** `value` and everything below it, parents first. */
function descendants(value: unknown): unknown[] {
  return [value, ...children(value).flatMap(descendants)];
}

function select(value: unknown, selector: Selector, root: unknown): unknown[] {
  switch (selector.kind) {
    case 'all':
      return children(value);
    case 'member':
      return isObject(value) && Object.hasOwn(value, selector.name) ? [value[selector.name]] : [];
    case 'index': {
      if (!Array.isArray(value)) return [];
      const index = selector.index < 0 ? value.length + selector.index : selector.index;
      return index >= 0 && index < value.length ? [value[index]] : [];
    }
    case 'slice':
      return Array.isArray(value) ? slice(value, selector) : [];
    case 'filter':
      return children(value).filter((child) => selector.matches(child, root));
    case 'union':
      return selector.selectors.flatMap((part) => select(value, part, root));
  }
}

function slice(
  values: unknown[],
  { start, end, step }: { start: number | null; end: number | null; step: number | null },
): unknown[] {
  const stride = step ?? 1;
  if (stride === 0) return [];
  const length = values.length;
  const clamp = (index: number) =>
    index < 0
      ? Math.max(length + index, stride > 0 ? 0 : -1)
      : Math.min(index, stride > 0 ? length : length - 1);
  const from = start === null ? (stride > 0 ? 0 : length - 1) : clamp(start);
  const to = end === null ? (stride > 0 ? length : -1) : clamp(end);
  const picked: unknown[] = [];
  for (let index = from; stride > 0 ? index < to : index > to; index += stride) {
    picked.push(values[index]);
  }
  return picked;
}
