<script lang="ts">
  import { onMount } from 'svelte';
  import { autocompletion } from '@codemirror/autocomplete';
  import { javascript } from '@codemirror/lang-javascript';
  import { linter, lintGutter } from '@codemirror/lint';
  import { EditorState, StateEffect, type Extension } from '@codemirror/state';
  import { EditorView, placeholder as placeholderText } from '@codemirror/view';

  import {
    editing,
    goToLine as showLine,
    insertLine as addLine,
    replaceText,
  } from '../../lib/code-editing';
  import { complete, toDiagnostics, type ScriptAssist } from '../../lib/script-assist';

  interface Props {
    value: string;
    /** Accessible name of the editor. */
    label: string;
    placeholder?: string;
    /** Checker and completion; without it a plain code editor. */
    assist?: ScriptAssist | undefined;
    /** As high as its container, scrolling inside. */
    fill?: boolean;
  }

  let { value = $bindable(), label, placeholder = '', assist, fill = false }: Props = $props();

  let host = $state<HTMLDivElement>();
  let view: EditorView | undefined;

  /** Wait this long after typing before checking (ms). */
  const CHECK_DELAY = 400;
  /** Milliseconds before checking again while the checker starts. */
  const RECHECK_DELAY = 500;
  /** Asks the linter to check the unchanged text again. */
  const recheck = StateEffect.define<null>();

  /** The script editor is at least a few lines high. */
  const size = EditorView.theme({ '.cm-content': { minHeight: '7.5em' } });

  const filled = EditorView.theme({
    '&': { height: '100%' },
    '.cm-scroller': { overflow: 'auto' },
  });

  /** Adds a line of code at the cursor. */
  export function insertLine(code: string): void {
    if (view) addLine(view, code);
  }

  /** Shows a line and puts the cursor there. */
  export function goToLine(line: number): void {
    if (view) showLine(view, line);
  }

  function extensions(): Extension[] {
    const base: Extension[] = [
      editing(label, (text) => (value = text)),
      javascript({ typescript: true }),
      placeholderText(placeholder),
      fill ? filled : size,
    ];
    if (!assist) return base;
    const checker = assist;
    return [
      ...base,
      lintGutter(),
      linter(
        async (current) => {
          const checked = await checker.check(current.state.doc.toString());
          // Syntax errors only for now: the full check follows once the
          // checker has started.
          if (checked.partial) {
            setTimeout(() => current.dispatch({ effects: recheck.of(null) }), RECHECK_DELAY);
          }
          return toDiagnostics(checked.items, current.state.doc.length);
        },
        {
          delay: CHECK_DELAY,
          needsRefresh: (update) =>
            update.transactions.some((transaction) =>
              transaction.effects.some((effect) => effect.is(recheck)),
            ),
        },
      ),
      autocompletion({ override: [(context) => complete(checker, context)] }),
    ];
  }

  onMount(() => {
    view = new EditorView({
      parent: host!,
      state: EditorState.create({ doc: value, extensions: extensions() }),
    });
    return () => view?.destroy();
  });

  // Changes from outside (another tab's draft) replace the text.
  $effect(() => {
    const text = value;
    if (view) replaceText(view, text);
  });
</script>

<div class="script-editor" class:script-editor--fill={fill} bind:this={host}></div>

<style>
  .script-editor {
    min-width: 0;
  }

  .script-editor--fill {
    height: 100%;
  }
</style>
