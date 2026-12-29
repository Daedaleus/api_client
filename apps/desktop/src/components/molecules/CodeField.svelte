<script lang="ts">
  import type { CodeLanguage } from '../../lib/code-language';
  import { fitsCodeView } from '../../lib/format';
  import CodeEditor from './CodeEditor.svelte';

  interface Props {
    value: string;
    /** Accessible name. */
    label: string;
    language: CodeLanguage;
    /** Whether the text has a problem (announced by screen readers). */
    invalid?: boolean;
  }

  let { value = $bindable(), label, language, invalid = false }: Props = $props();
</script>

{#if fitsCodeView(value)}
  <CodeEditor {label} {language} {invalid} bind:value />
{:else}
  <!-- The code editor would freeze on lines this long. -->
  <textarea
    class="code-field"
    spellcheck="false"
    aria-label={label}
    aria-invalid={invalid}
    bind:value></textarea>
{/if}

<style>
  .code-field {
    min-height: 160px;
    padding: var(--space-m);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    background: var(--color-code-bg);
    color: var(--color-text);
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
    line-height: 1.5;
    resize: vertical;
  }
</style>
