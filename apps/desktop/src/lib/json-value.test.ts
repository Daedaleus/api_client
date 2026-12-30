import { describe, expect, it } from 'vitest';

import { jsonPathOf, testFor, valueAt, variableFor, variableNameOf, withCode } from './json-value';
import { queryJson } from './jsonpath';

const DOCUMENT = {
  items: [
    { id: 1, tags: ['a', 'b}"]'] },
    { id: 2, 'odd "name\'s': null },
  ],
  total: -1.5e3,
  none: {},
  empty: [],
  ok: true,
};
const TEXT = JSON.stringify(DOCUMENT, null, 2);

/** The value at the first place where `part` is written, `into` characters in. */
const at = (part: string, into = 0) => valueAt(TEXT, TEXT.indexOf(part) + into);

describe('valueAt', () => {
  it('finds the innermost value, a name counting as its value', () => {
    expect(at('1,')).toEqual({ path: ['items', 0, 'id'], source: '1' });
    expect(at('"id": 2', 2)).toEqual({ path: ['items', 1, 'id'], source: '2' });
    expect(at('"b}', 3)).toEqual({ path: ['items', 0, 'tags', 1], source: '"b}\\"]"' });
    expect(at('-1500', 5)).toEqual({ path: ['total'], source: '-1500' });
    expect(at('null')).toEqual({ path: ['items', 1, 'odd "name\'s'], source: 'null' });
    expect(at('{}', 1)).toEqual({ path: ['none'], source: '{}' });
    expect(at('[]', 1)).toEqual({ path: ['empty'], source: '[]' });
  });

  it('is the object or array around a place between values', () => {
    expect(valueAt(TEXT, 0)).toEqual({ path: [], source: TEXT });
    expect(valueAt(TEXT, TEXT.length)).toEqual({ path: [], source: TEXT });
    const [first] = at('{\n      "id": 1').path.slice(-1);
    expect(first).toBe(0);
    expect(valueAt(' 7 ', 1)).toEqual({ path: [], source: '7' });
    expect(valueAt('[1 , 2]', 4).path).toEqual([]);
  });

  it('agrees with JSON.parse everywhere', () => {
    for (let offset = 0; offset <= TEXT.length; offset += 1) {
      const { path, source } = valueAt(TEXT, offset);
      const value = path.reduce<unknown>(
        (inner, step) => (inner as Record<string, unknown>)[String(step)],
        DOCUMENT,
      );
      expect(JSON.parse(source)).toEqual(value);
      expect(queryJson(DOCUMENT, jsonPathOf(path))).toEqual([value]);
    }
  });
});

describe('the code for a value', () => {
  /** Runs `code` with a response of the document. */
  function run(code: string) {
    const results: [string, unknown, unknown][] = [];
    const set: Record<string, unknown> = {};
    let current = '';
    const test = (name: string, check: () => void) => {
      current = name;
      check();
    };
    const expectValue = (actual: unknown) => ({
      toBe: (expected: unknown) => results.push([current, actual, expected]),
    });
    const env = { set: (name: string, value: unknown) => (set[name] = value) };
    new Function('res', 'test', 'expect', 'env', code)(
      { json: () => DOCUMENT },
      test,
      expectValue,
      env,
    );
    return { results, set };
  }

  it('checks what the value is now', () => {
    expect(testFor(at('1,'))).toBe(
      "test('$.items[0].id', () => {\n  expect(res.json().items[0].id).toBe(1);\n});",
    );
    for (const value of [at('1,'), at('"b}'), at('null'), at('{}'), at('[]'), at('true')]) {
      const { results } = run(testFor(value));
      expect(results).toHaveLength(1);
      const [name, actual, expected] = results[0]!;
      expect(name).toBe(jsonPathOf(value.path));
      expect(actual).toBe(expected);
    }
  });

  it('keeps the value under the name of its member', () => {
    expect(variableFor(at('1,'))).toBe("env.set('id', res.json().items[0].id);");
    expect(run(variableFor(at('"b}'))).set).toEqual({ tags: 'b}"]' });
    expect(run(variableFor(at('null'))).set).toEqual({ 'odd "name\'s': 'null' });
    expect(run(variableFor(at('{}'))).set).toEqual({ none: '{}' });
    expect(variableNameOf([])).toBe('value');
    expect(variableNameOf([' '])).toBe('value');
  });

  it('goes to the end of the script, once', () => {
    expect(withCode('', 'a();')).toBe('a();\n');
    expect(withCode('x();\n\n', 'a();')).toBe('x();\na();\n');
    expect(withCode('x();\na();\n', 'a();')).toBe('x();\na();\n');
  });
});
