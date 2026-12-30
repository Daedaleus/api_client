<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import { languageOf } from '../../lib/code-language';
  import { fitsCodeView, formatBytes } from '../../lib/format';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import { JsonPathError, queryJson } from '../../lib/jsonpath';
  import { jsonValueAt, type PickedValue } from '../../lib/json-value';
  import type { BodyView, UserText } from '../../lib/types';
  import { xmlValueAt } from '../../lib/xml-value';
  import CodeViewer from './CodeViewer.svelte';

  interface Props {
    body: BodyView;
    sizeBytes: number;
    /** The response's `Content-Type`, for the syntax colours. */
    contentType?: string | undefined;
    /** Saves the whole body (as received) to a file; missing if it cannot be. */
    onsave?: (() => void) | undefined;
    /** Adds code to the script after the response; missing if there is none to add to. */
    onscript?: ((code: string) => void) | undefined;
  }

  let { body, sizeBytes, contentType, onsave, onscript }: Props = $props();

  let filter = $state('');
  let copied = $state(false);

  /** The filter result as text, or why there is none. */
  let filtered = $derived.by((): { text: string } | { problem: UserText } | null => {
    const path = filter.trim();
    if (!body.pretty || path === '' || path === '$') return null;
    let document: unknown;
    try {
      document = JSON.parse(body.text);
    } catch {
      return { problem: { key: 'response.filter_unparsable', args: {} } };
    }
    try {
      const found = queryJson(document, path);
      if (found.length === 0) return { problem: { key: 'response.filter_none', args: {} } };
      return { text: JSON.stringify(found.length === 1 ? found[0] : found, null, 2) };
    } catch (error) {
      if (error instanceof JsonPathError) return { problem: { key: error.key, args: error.args } };
      throw error;
    }
  });

  /** What the code view shows and the copy button copies. */
  let shown = $derived(filtered !== null && 'text' in filtered ? filtered.text : body.text);

  let language = $derived(body.pretty ? 'json' : body.xml ? 'xml' : languageOf(shown, contentType));

  /** The chosen value of a complete JSON or XML body, and what was done with it. */
  let chosen = $state<PickedValue | null>(null);
  let done = $state<'test' | 'variable' | 'path' | null>(null);

  // Another text: the place chosen in the last one means nothing in it.
  $effect(() => {
    void shown;
    chosen = null;
  });

  function choose(offset: number) {
    // The result of a filter does not say where its values come from.
    if (body.truncated || shown !== body.text) return;
    if (body.pretty) chosen = jsonValueAt(shown, offset);
    else if (body.xml) chosen = xmlValueAt(shown, offset);
    else return;
    done = null;
  }

  function addToScript(kind: 'test' | 'variable') {
    if (!chosen) return;
    onscript?.(chosen[kind]);
    done = kind;
  }

  async function copyPath() {
    if (!chosen) return;
    try {
      await navigator.clipboard.writeText(chosen.path);
      done = 'path';
    } catch {
      // No clipboard access: the path is shown and can be selected.
    }
  }

  async function copy() {
    try {
      await navigator.clipboard.writeText(shown);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch {
      // No clipboard access: the text is still selectable.
    }
  }
</script>

<div class="response-body">
  <div class="response-body__tools">
    {#if body.pretty}
      <input
        class="response-body__filter"
        type="search"
        spellcheck="false"
        aria-label={i18n.t('response.filter')}
        placeholder={i18n.t('response.filter_placeholder')}
        bind:value={filter}
      />
    {/if}
    {#if !body.binary && body.text !== ''}
      <Button onclick={copy}>
        {copied
          ? i18n.t('response.copied')
          : i18n.t(
              filtered !== null && 'text' in filtered
                ? 'response.copy_result'
                : 'response.copy_body',
            )}
      </Button>
    {/if}
    {#if onsave}
      <Button onclick={onsave}>{i18n.t('response.save_body')}</Button>
    {/if}
  </div>
  {#if filtered !== null && 'problem' in filtered}
    <p class="response-body__note" role="status">{i18n.text(filtered.problem)}</p>
  {/if}
  {#if body.binary}
    <p class="response-body__note">
      {i18n.t('response.body.binary', { size: formatBytes(sizeBytes) })}
    </p>
  {:else if body.text === ''}
    <p class="response-body__note">{i18n.t('response.body.none')}</p>
  {:else}
    {#if body.truncated}
      <p class="response-body__note">
        {i18n.t('response.body.truncated', { size: formatBytes(body.text.length) })}
      </p>
    {/if}
    {#if chosen}
      <div class="response-body__value" role="group" aria-label={i18n.t('response.value')}>
        <span class="response-body__chosen">
          <code class="response-body__path">{chosen.path}</code>
          <code class="response-body__source">{chosen.source}</code>
        </span>
        {#if done}
          <span class="response-body__done" role="status">{i18n.t(`response.value_${done}`)}</span>
        {/if}
        {#if onscript}
          <Button onclick={() => addToScript('test')}>{i18n.t('response.as_test')}</Button>
          <Button onclick={() => addToScript('variable')}>{i18n.t('response.as_variable')}</Button>
        {/if}
        <Button onclick={() => void copyPath()}>{i18n.t('response.copy_path')}</Button>
      </div>
    {/if}
    {#if fitsCodeView(shown)}
      <div class="response-body__text response-body__text--code">
        <CodeViewer
          text={shown}
          {language}
          label={i18n.t(
            filtered !== null && 'text' in filtered ? 'response.filter_result' : 'response.body',
          )}
          onplace={choose}
        />
      </div>
    {:else}
      <pre class="response-body__text">{shown}</pre>
    {/if}
  {/if}
</div>

<style>
  .response-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
  }

  .response-body__tools {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-s);
    padding: var(--space-s) var(--space-m) 0;
  }

  .response-body__filter {
    flex: 1;
    min-width: 0;
    height: 30px;
    padding: 0 var(--space-s);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    background: var(--color-surface);
    color: var(--color-text);
    font-family: var(--font-mono);
  }

  .response-body__note {
    margin: 0;
    padding: 0 var(--space-l);
    color: var(--color-muted);
  }

  .response-body__value {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-s);
    margin: 0 var(--space-m);
    padding: var(--space-xs) var(--space-xs) var(--space-xs) var(--space-s);
    border-radius: 6px;
    background: var(--color-raised);
  }

  .response-body__chosen {
    flex: 1;
    min-width: 120px;
    display: flex;
    gap: var(--space-m);
    font-size: var(--font-size-s);
    white-space: nowrap;
  }

  .response-body__path {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--color-link);
  }

  .response-body__source {
    flex: 1 1 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--color-muted);
  }

  .response-body__done {
    color: var(--color-success);
    font-size: var(--font-size-s);
  }

  .response-body__text {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: var(--space-l);
    overflow: auto;
    background: var(--color-code-bg);
    font-family: var(--font-mono);
    font-size: var(--font-size-m);
    line-height: 1.6;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  /* The code viewer scrolls itself and fills the space. */
  .response-body__text--code {
    display: flex;
    flex-direction: column;
    padding: 0;
    overflow: hidden;
  }
</style>
