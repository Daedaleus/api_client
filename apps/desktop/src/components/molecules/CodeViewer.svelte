<script lang="ts">
  import { onMount } from 'svelte';
  import { defaultKeymap } from '@codemirror/commands';
  import { codeFolding, foldGutter, foldKeymap } from '@codemirror/language';
  import { highlightSelectionMatches, search, searchKeymap } from '@codemirror/search';
  import { EditorState, type Extension } from '@codemirror/state';
  import { EditorView, keymap, lineNumbers } from '@codemirror/view';

  import { type CodeLanguage, languageSupport } from '../../lib/code-language';
  import { codeTheme } from '../../lib/codemirror-theme';

  interface Props {
    text: string;
    /** What to highlight and fold it as. */
    language?: CodeLanguage;
    /** Accessible name. */
    label: string;
    /** The cursor was put somewhere in the text (from its start). */
    onplace?: ((offset: number) => void) | undefined;
  }

  let { text, language = 'plain', label, onplace }: Props = $props();

  let host = $state<HTMLDivElement>();
  let view: EditorView | undefined;

  /** Fills its panel; only the visible lines are drawn, so large bodies stay quick. */
  const layout = EditorView.theme({
    '&': { height: '100%' },
    '.cm-scroller': { overflow: 'auto' },
  });

  function viewState(content: string, shownAs: CodeLanguage): EditorState {
    const extensions: Extension[] = [
      languageSupport(shownAs),
      EditorState.readOnly.of(true),
      lineNumbers(),
      codeFolding(),
      foldGutter(),
      search({ top: true }),
      highlightSelectionMatches(),
      keymap.of([...searchKeymap, ...foldKeymap, ...defaultKeymap]),
      EditorView.contentAttributes.of({ 'aria-label': label, 'aria-readonly': 'true' }),
      EditorView.updateListener.of((update) => {
        if (update.selectionSet) onplace?.(update.state.selection.main.head);
      }),
      codeTheme,
      layout,
    ];
    return EditorState.create({ doc: content, extensions });
  }

  onMount(() => {
    view = new EditorView({ parent: host!, state: viewState(text, language) });
    return () => view?.destroy();
  });

  // A new response replaces the whole view (text and language).
  $effect(() => {
    const content = text;
    const shownAs = language;
    if (view && content !== view.state.doc.toString()) view.setState(viewState(content, shownAs));
  });
</script>

<div class="code-viewer" bind:this={host} data-length={text.length}></div>

<style>
  .code-viewer {
    height: 100%;
    min-height: 0;
  }
</style>
