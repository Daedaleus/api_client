// What every editable CodeMirror view of the app has in common: undo,
// brackets, keys, and passing the text on.

import { closeBrackets, closeBracketsKeymap, completionKeymap } from '@codemirror/autocomplete';
import { defaultKeymap, history, historyKeymap } from '@codemirror/commands';
import { bracketMatching, indentOnInput } from '@codemirror/language';
import { lintKeymap } from '@codemirror/lint';
import type { Extension } from '@codemirror/state';
import {
  Decoration,
  type DecorationSet,
  EditorView,
  keymap,
  lineNumbers,
  MatchDecorator,
  ViewPlugin,
  type ViewUpdate,
} from '@codemirror/view';

import { codeTheme } from './codemirror-theme';

/** An editor named `label` that reports its text after every change. */
export function editing(label: string, onchange: (text: string) => void): Extension[] {
  return [
    lineNumbers(),
    history(),
    indentOnInput(),
    bracketMatching(),
    closeBrackets(),
    // Tab is left to move the focus (keyboard users must get out again).
    keymap.of([
      ...closeBracketsKeymap,
      // Ctrl+Enter sends the request (workspace shortcut), not a new line.
      ...defaultKeymap.filter((binding) => binding.key !== 'Mod-Enter'),
      ...historyKeymap,
      ...completionKeymap,
      ...lintKeymap,
    ]),
    EditorView.contentAttributes.of({ 'aria-label': label }),
    EditorView.updateListener.of((update) => {
      if (update.docChanged) onchange(update.state.doc.toString());
    }),
    codeTheme,
  ];
}

/**
 * Replaces the text of `view` if it is another one (a change from outside).
 * Line breaks do not count: the editor always has `\n`, files on Windows
 * often `\r\n`, and only opening one must not change it.
 */
export function replaceText(view: EditorView, text: string): void {
  if (text.replace(/\r\n?/g, '\n') === view.state.doc.toString()) return;
  view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
}

/** The nearest line above `number` that is not blank, or that line itself. */
function filledLine(view: EditorView, number: number) {
  const { doc } = view.state;
  let line = doc.line(number);
  while (line.text.trim() === '' && line.number > 1) line = doc.line(line.number - 1);
  return line;
}

/**
 * Adds `code` as a line of its own at the cursor: in place of a blank line,
 * otherwise below; indented like its surroundings.
 */
export function insertLine(view: EditorView, code: string): void {
  const { doc, selection } = view.state;
  const line = doc.lineAt(selection.main.head);
  const above = filledLine(view, line.number);
  const opens = /[{([]\s*$/.test(above.text);
  const text = /^\s*/.exec(above.text)![0] + (opens ? '  ' : '') + code;
  const blank = line.text.trim() === '';
  const from = blank ? line.from : line.to;
  const insert = blank ? text : `\n${text}`;
  view.dispatch({
    changes: { from, to: line.to, insert },
    selection: { anchor: from + insert.length },
    scrollIntoView: true,
    userEvent: 'input',
  });
  view.focus();
}

/** Shows line `number` (from 1) and puts the cursor there. */
export function goToLine(view: EditorView, number: number): void {
  const { doc } = view.state;
  const { from } = doc.line(Math.min(Math.max(number, 1), doc.lines));
  view.dispatch({
    selection: { anchor: from },
    effects: EditorView.scrollIntoView(from, { y: 'center' }),
  });
  view.focus();
}

const variables = new MatchDecorator({
  regexp: /\{\{[^{}]+\}\}/g,
  decoration: Decoration.mark({ class: 'cm-variable' }),
});

/** Marks `{{variables}}`. */
export const variableMarks: Extension = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;

    constructor(view: EditorView) {
      this.decorations = variables.createDeco(view);
    }

    update(update: ViewUpdate) {
      this.decorations = variables.updateDeco(update, this.decorations);
    }
  },
  { decorations: (plugin) => plugin.decorations },
);
