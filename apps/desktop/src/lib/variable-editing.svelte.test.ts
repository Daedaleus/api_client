import { CompletionContext } from '@codemirror/autocomplete';
import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from './i18n/i18n.svelte';
import { completeVariables, variableInfoElement } from './variable-editing';
import { placeholderAt, type VariableInfo } from './variables';

const known = new Map<string, VariableInfo>([
  ['userId', { value: '42', source: 'folder', where: 'Users' }],
  ['empty', { value: '', source: 'request' }],
]);

/** Completes `text` at `|` with the first suggestion. */
function completed(text: string) {
  const [before, behind] = text.split('|') as [string, string];
  const caret = before.length;
  const state = EditorState.create({ doc: before + behind });
  const view = new EditorView({ state });
  const result = completeVariables(new CompletionContext(state, caret, false), () => known);
  const option = result?.options[0];
  if (!result || typeof option?.apply !== 'function') return null;
  option.apply(view, option, result.from, caret);
  const { doc, selection } = view.state;
  const after = doc.toString();
  return `${after.slice(0, selection.main.head)}|${after.slice(selection.main.head)}`;
}

describe('variables in a code editor', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('completes the name and closes the placeholder once', () => {
    expect(completed('{"id": "{{us|"}')).toBe('{"id": "{{userId}}|"}');
    expect(completed('{"id": "{{us|}}"}')).toBe('{"id": "{{userId}}|"}');
    expect(completed('a\n{{ us|')).toBe('a\n{{ userId}}|');
    expect(completed('{"id": us|}')).toBeNull();
  });

  it('says what a suggestion is worth and where it comes from', () => {
    const state = EditorState.create({ doc: '{{us' });
    const result = completeVariables(new CompletionContext(state, 4, false), () => known);
    expect(result?.options).toMatchObject([{ label: 'userId', detail: '42 · folder “Users”' }]);
  });

  it('finds the placeholder under the mouse', () => {
    const text = 'x {{userId}} {{nope}}';
    expect(placeholderAt(text, 5, known)).toMatchObject({ name: 'userId', from: 2, to: 12 });
    expect(placeholderAt(text, 15, known)).toMatchObject({ name: 'nope', info: null });
    expect(placeholderAt(text, 0, known)).toBeNull();
    expect(placeholderAt('{{$today}}', 4, known)?.info?.source).toBe('dynamic');
    expect(placeholderAt('plain', 2, known)).toBeNull();
  });

  it('describes it, also without value or when unknown', () => {
    const parts = (name: string, info: VariableInfo | null) =>
      [...variableInfoElement(name, info).children].map((part) => part.textContent);
    expect(parts('userId', known.get('userId')!)).toEqual(['userId', '42', 'folder “Users”']);
    expect(parts('empty', known.get('empty')!)).toEqual(['empty', 'empty text', 'request']);
    expect(parts('nope', null)).toEqual(['nope', 'unknown', 'not defined anywhere']);
  });
});
