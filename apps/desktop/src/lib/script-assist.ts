// The script editor's checker and completion (ADR S2): what the backend
// answers, turned into CodeMirror diagnostics and completions. Positions
// are JavaScript string offsets on both sides.

import type { CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import type { Diagnostic } from '@codemirror/lint';

import type { Api } from './api';
import { toUserText } from './errors';
import { i18n } from './i18n/i18n.svelte';
import { completeName, type ScriptNames } from './script-names';
import type { CompletionView, DiagnosticView, ScriptKind } from './types';

/** The answer to a check. */
export interface Checked {
  items: DiagnosticView[];
  /** Only syntax errors: the checker is still starting, ask again soon. */
  partial: boolean;
}

/** Checks and completes scripts. */
export interface ScriptAssist {
  check(source: string): Promise<Checked>;
  complete(source: string, offset: number): Promise<CompletionView[]>;
  /** What the script can name now; without it, strings are not completed. */
  names?(): ScriptNames;
}

/**
 * The backend's checker, with the `names` of the collection for strings. A
 * checker that cannot answer is reported as a note at the start.
 */
export function apiAssist(api: Api, kind: ScriptKind, names: () => ScriptNames): ScriptAssist {
  return {
    names,
    async check(source) {
      try {
        const result = await api.assist({ type: 'check', kind, source });
        return result.type === 'diagnostics'
          ? { items: result.items, partial: result.partial }
          : { items: [], partial: false };
      } catch (error) {
        const message = i18n.text(toUserText(error));
        return { items: [{ from: 0, to: 0, severity: 'info', message }], partial: false };
      }
    },
    async complete(source, offset) {
      try {
        const result = await api.assist({ type: 'complete', kind, source, offset });
        return result.type === 'completions' ? result.items : [];
      } catch {
        return [];
      }
    },
  };
}

/** The checker's findings as CodeMirror diagnostics, inside a document of `length`. */
export function toDiagnostics(items: DiagnosticView[], length: number): Diagnostic[] {
  return items.map((item) => {
    const from = Math.min(item.from, length);
    return {
      from,
      to: Math.max(from, Math.min(item.to, length)),
      severity: item.severity,
      message: item.message,
    };
  });
}

/** Characters of names that completions replace. */
const WORD = /[\w$]*/;

/**
 * Suggestions at the cursor: names of the collection in strings (see
 * `completeName`), else what the checker knows – after a `.`, while typing a name, or when asked
 * (Ctrl+Space). Nothing in the middle of nowhere.
 */
export async function complete(
  assist: ScriptAssist,
  context: CompletionContext,
): Promise<CompletionResult | null> {
  const names = assist.names && completeName(assist.names(), context);
  if (names) return names.options.length > 0 ? names : null;
  const word = context.matchBefore(WORD);
  if (!word) return null;
  const afterDot = context.state.sliceDoc(word.from - 1, word.from) === '.';
  if (word.from === word.to && !afterDot && !context.explicit) return null;
  const items = await assist.complete(context.state.doc.toString(), context.pos);
  if (items.length === 0) return null;
  return {
    from: word.from,
    options: items.map((item) => ({ label: item.label, type: item.kind })),
    // Not if the text around the name was replaced.
    validFor: (text, from, _to, state) =>
      /^[\w$]*$/.test(text) && (state.sliceDoc(from - 1, from) === '.') === afterDot,
  };
}
