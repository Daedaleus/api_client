<script lang="ts">
  import { onMount } from 'svelte';
  import { autocompletion } from '@codemirror/autocomplete';
  import { Compartment, EditorState } from '@codemirror/state';
  import { EditorView } from '@codemirror/view';

  import { editing, replaceText, variableMarks } from '../../lib/code-editing';
  import { type CodeLanguage, languageSupport } from '../../lib/code-language';
  import { useVariables } from '../../lib/variable-context';
  import { completeVariables, variableHover } from '../../lib/variable-editing';
  import { completeXml } from '../../lib/xml-text';

  interface Props {
    value: string;
    /** Accessible name of the editor. */
    label: string;
    /** Syntax colours; may change while typing. */
    language: CodeLanguage;
    /** Whether the text has a problem (announced by screen readers). */
    invalid?: boolean;
  }

  let { value = $bindable(), label, language, invalid = false }: Props = $props();

  const help = useVariables();
  let host = $state<HTMLDivElement>();
  let view: EditorView | undefined;
  const parser = new Compartment();
  const validity = new Compartment();

  const size = EditorView.theme({
    '.cm-content': { minHeight: '160px' },
    '.cm-scroller': { maxHeight: '60vh', overflow: 'auto' },
  });

  const validityOf = (problem: boolean) =>
    EditorView.contentAttributes.of({ 'aria-invalid': String(problem) });

  onMount(() => {
    view = new EditorView({
      parent: host!,
      state: EditorState.create({
        doc: value,
        extensions: [
          editing(label, (text) => (value = text)),
          EditorView.lineWrapping,
          parser.of(languageSupport(language)),
          validity.of(validityOf(invalid)),
          variableMarks,
          variableHover(() => help.variables),
          autocompletion({
            override: [
              (context) => completeVariables(context, () => help.variables),
              (context) => (language === 'xml' ? completeXml(context) : null),
            ],
          }),
          size,
        ],
      }),
    });
    return () => view?.destroy();
  });

  // Changes from outside (another tab's draft) replace the text.
  $effect(() => {
    const text = value;
    if (view) replaceText(view, text);
  });

  $effect(() => {
    const support = languageSupport(language);
    view?.dispatch({ effects: parser.reconfigure(support) });
  });

  $effect(() => {
    const attributes = validityOf(invalid);
    view?.dispatch({ effects: validity.reconfigure(attributes) });
  });
</script>

<div class="code-editor" bind:this={host}></div>

<style>
  .code-editor {
    min-width: 0;
  }
</style>
