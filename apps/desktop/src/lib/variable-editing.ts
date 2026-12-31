// `{{variables}}` in a CodeMirror editor: suggestions after `{{` and a popup
// with the value under the mouse.

import type { Completion, CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import type { Extension } from '@codemirror/state';
import { hoverTooltip } from '@codemirror/view';

import { describeSource, describeVariable } from './variable-text';
import { placeholderAt, suggestionAt, suggestionsFor, type VariableInfo } from './variables';

type Known = () => ReadonlyMap<string, VariableInfo>;

/** Suggests the variables that fit after `{{`. */
export function completeVariables(
  context: CompletionContext,
  known: Known,
): CompletionResult | null {
  const line = context.state.doc.lineAt(context.pos);
  const open = suggestionAt(line.text, context.pos - line.from);
  if (!open) return null;
  const variables = known();
  const options = suggestionsFor(variables, open.typed).map((name): Completion => {
    const info = variables.get(name)!;
    return {
      label: name,
      detail: `${info.value} · ${describeSource(info)}`,
      type: 'variable',
      apply: (view, _completion, from, to) => {
        // The editor closes brackets itself: they are not doubled.
        const closed = /^\s*\}{1,2}/.exec(view.state.sliceDoc(to, line.to + 2))?.[0].length ?? 0;
        const insert = `${name}}}`;
        view.dispatch({
          changes: { from, to: to + closed, insert },
          selection: { anchor: from + insert.length },
          userEvent: 'input.complete',
        });
      },
    };
  });
  // In the order given: own variables first.
  return { from: context.pos - open.typed.length, options, filter: false };
}

/** Name, value and origin of a variable as an element. */
export function variableInfoElement(name: string, info: VariableInfo | null): HTMLElement {
  const [, value, source] = describeVariable(name, info);
  const dom = document.createElement('div');
  dom.className = 'cm-variable-info';
  // Name and origin share the first line, the value is below (see the theme).
  for (const [part, text] of Object.entries({ name, value, source })) {
    const element = dom.appendChild(document.createElement('span'));
    element.className = `cm-variable-info__${part}`;
    element.textContent = text;
  }
  return dom;
}

/** Shows what the variable under the mouse stands for. */
export function variableHover(known: Known): Extension {
  return hoverTooltip((view, pos) => {
    const line = view.state.doc.lineAt(pos);
    const found = placeholderAt(line.text, pos - line.from, known());
    if (!found) return null;
    return {
      pos: line.from + found.from,
      end: line.from + found.to,
      above: true,
      create: () => ({ dom: variableInfoElement(found.name, found.info) }),
    };
  });
}
