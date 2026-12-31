import { CompletionContext } from '@codemirror/autocomplete';
import { xml } from '@codemirror/lang-xml';
import { syntaxTree } from '@codemirror/language';
import { EditorState } from '@codemirror/state';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { completeXml, xmlNames, xmlProblem } from './xml-text';

const ORDER = `<s:Envelope xmlns:s="urn:s" xmlns="urn:o">
  <s:Body><item id="7" s:kind="tea">green
     tea</item><item id="8"/><long>${'x'.repeat(60)}</long></s:Body>
</s:Envelope>`;

afterEach(() => vi.restoreAllMocks());

describe('xmlNames', () => {
  it('lists every path and attribute once, with its first value', () => {
    expect(xmlNames([ORDER, '<broken>', '<Fault code="1"/>'])).toEqual({
      paths: [
        { name: '/Envelope', value: '' },
        { name: '/Envelope/Body', value: '' },
        { name: '/Envelope/Body/item', value: 'green tea' },
        { name: '/Envelope/Body/long', value: `${'x'.repeat(40)}…` },
        { name: '/Fault', value: '' },
      ],
      attributes: [
        { name: 'id', value: '7' },
        { name: 'kind', value: 'tea' },
        { name: 'code', value: '1' },
      ],
    });
  });

  it('stops at a number nobody reads', () => {
    const many = Array.from({ length: 600 }, (_, index) => `<a${index}/>`).join('');
    expect(xmlNames([`<all>${many}</all>`]).paths).toHaveLength(500);
  });
});

describe('xmlProblem', () => {
  it('is null for valid and empty text', () => {
    for (const text of ['', '  ', ORDER, '<a>{{value}}</a>']) expect(xmlProblem(text)).toBeNull();
  });

  it('tells what is wrong', () => {
    expect(xmlProblem('<a><b></a>')).toMatch(/\S/);
  });

  it('shortens what a browser says to place and reason', () => {
    const answer = new DOMParser().parseFromString(
      `<html><parsererror><h3>This page contains the following errors:</h3><div>error on line 2 at column 5: Opening and ending tag mismatch: b and a
</div><h3>Below is a rendering</h3></parsererror></html>`,
      'text/xml',
    );
    vi.spyOn(DOMParser.prototype, 'parseFromString').mockReturnValue(answer);
    expect(xmlProblem('<a>')).toBe('2:5 Opening and ending tag mismatch: b and a');
  });
});

describe('completeXml', () => {
  /** The labels suggested at `|`. */
  function at(text: string, explicit = false) {
    const pos = text.indexOf('|');
    const doc = text.slice(0, pos) + text.slice(pos + 1);
    const state = EditorState.create({ doc, extensions: xml() });
    const result = completeXml(new CompletionContext(state, pos, explicit));
    return result?.options.map(({ label }) => label) ?? null;
  }

  it('suggests the elements of the text, but not the one being typed', () => {
    expect(at('<o:a><o:b>1</o:b><o|</o:a>')).toEqual(['o:a', 'o:b']);
    expect(at('<a><b/><|</a>')).toEqual(['a', 'b']);
  });

  it('does not depend on how far the editor has parsed', () => {
    // A clock that jumps leaves the editor no time to parse the text at first.
    let now = 0;
    const clock = vi.spyOn(Date, 'now').mockImplementation(() => (now += 1000));
    const doc = `<all>${'<a>1</a>'.repeat(200)}<`;
    const state = EditorState.create({ doc, extensions: xml() });
    expect(syntaxTree(state).length).toBeLessThan(doc.length);
    // From here on it stands still, so a busy computer cannot use up the time.
    clock.mockImplementation(() => now);
    const result = completeXml(new CompletionContext(state, doc.length, false));
    clock.mockRestore();
    expect(result?.options.map(({ label }) => label)).toEqual(['all', 'a']);
  });

  it('suggests the end tag that is due', () => {
    expect(at('<a><b>1</|')).toEqual(['b>']);
  });

  it('is quiet in text unless asked', () => {
    expect(at('<a>x|</a>')).toBeNull();
    expect(at('<a>x |</a>', true)).toContain('<a');
  });
});
