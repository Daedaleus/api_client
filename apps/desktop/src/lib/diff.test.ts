import { describe, expect, it } from 'vitest';

import { bodyChanges, headerChanges } from './compare';
import { diffLines, folded, type DiffLine } from './diff';

const SIGNS = { same: ' ', removed: '-', added: '+' } as const;
const marked = (lines: DiffLine[]) => lines.map(({ kind, text }) => SIGNS[kind] + text);
const diff = (before: string, after: string) =>
  marked(diffLines(before.split('').join('\n'), after.split('').join('\n')));

describe('diffLines', () => {
  it('finds added, removed and changed lines', () => {
    expect(diff('abc', 'abc')).toEqual([' a', ' b', ' c']);
    expect(diff('abc', 'axc')).toEqual([' a', '-b', '+x', ' c']);
    expect(diff('', 'ab')).toEqual(['+a', '+b']);
    expect(diff('ab', '')).toEqual(['-a', '-b']);
    expect(diffLines('', '')).toEqual([]);
  });

  it('gives both texts back with the fewest changes', () => {
    const texts = ['abcabba', 'cbabac', 'xaxbxcx', 'abcdef', 'fedcba', 'aabbaabb', 'q'];
    for (const before of texts) {
      for (const after of texts) {
        const lines = diffLines(before.split('').join('\n'), after.split('').join('\n'));
        const side = (left: DiffLine['kind']) =>
          lines
            .filter(({ kind }) => kind !== left)
            .map(({ text }) => text)
            .join('');
        expect(side('added')).toBe(before);
        expect(side('removed')).toBe(after);
        const changes = lines.filter(({ kind }) => kind !== 'same').length;
        expect(changes).toBe(before.length + after.length - 2 * longestCommon(before, after));
      }
    }
  });

  it('gives up on very different texts', () => {
    const many = (prefix: string) =>
      Array.from({ length: 3_000 }, (_, i) => `${prefix}${i}`).join('\n');
    const lines = diffLines(many('a'), many('b'));
    expect(lines).toHaveLength(6_000);
  });

  it('leaves out what is far from a change', () => {
    const shown = folded(diffLines('a\nb\nc\nd\ne\nf', 'a\nb\nc\nd\ne\nx'), 1);
    expect(shown[0]).toEqual({ kind: 'gap', count: 4 });
    expect(shown).toHaveLength(4);
  });
});

/** Length of the longest common subsequence, the slow and simple way. */
function longestCommon(a: string, b: string): number {
  if (a === '' || b === '') return 0;
  if (a[0] === b[0]) return 1 + longestCommon(a.slice(1), b.slice(1));
  return Math.max(longestCommon(a.slice(1), b), longestCommon(a, b.slice(1)));
}

describe('comparing responses', () => {
  const json = (value: unknown) => ({
    text: typeof value === 'string' ? value : JSON.stringify(value, null, 2),
    pretty: true,
    xml: false,
    truncated: false,
    binary: false,
  });

  it('ignores the order of JSON fields', () => {
    const lines = bodyChanges(
      json({ a: 1, b: { d: [1], c: 2 } }),
      json({ b: { c: 2, d: [1] }, a: 1 }),
    );
    expect(lines.every(({ kind }) => kind === 'same')).toBe(true);
  });

  it('does not hide differences reading JSON would lose', () => {
    const id = (digits: string) => json(`{\n  "id": ${digits}\n}`);
    const lines = bodyChanges(id('12345678901234567891'), id('12345678901234567892'));
    expect(lines.filter(({ kind }) => kind !== 'same')).toHaveLength(2);
    expect(bodyChanges(json('{'), json('['))).toHaveLength(2);
  });

  it('lists headers that differ', () => {
    const header = (name: string, value: string) => ({ name, value });
    expect(
      headerChanges(
        [header('ETag', '1'), header('Vary', 'a'), header('X-Old', 'x')],
        [
          header('etag', '2'),
          header('vary', 'a'),
          header('Set-Cookie', 'a'),
          header('set-cookie', 'b'),
        ],
      ),
    ).toEqual([
      { name: 'etag', before: '1', after: '2' },
      { name: 'set-cookie', before: null, after: 'a, b' },
      { name: 'x-old', before: 'x', after: null },
    ]);
  });
});
