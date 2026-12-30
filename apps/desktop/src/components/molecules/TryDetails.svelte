<script lang="ts">
  // What came back for one tried value.
  import Button from '../atoms/Button.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { TriesState, TryEntry } from '../../lib/workspace/tries.svelte';

  let { tries, entry }: { tries: TriesState; entry: TryEntry } = $props();

  /** Enough to recognise an answer; the tab shows the rest. */
  const PREVIEW = 4000;

  let { result, outcome } = $derived(entry);
  let body = $derived(outcome.kind === 'completed' ? outcome.body.text.slice(0, PREVIEW) : '');
</script>

<section class="try-details" aria-label={i18n.t('runner.details')}>
  <header class="try-details__header">
    <h3 class="try-details__title">{entry.value}</h3>
    <Button onclick={() => void tries.openEntry(entry)}>{i18n.t('runner.open')}</Button>
  </header>
  {#if result.outcome.kind === 'failed'}
    <p class="try-details__failure">{i18n.text(result.outcome.error)}</p>
  {/if}
  {#if body}
    <pre class="try-details__body">{body}</pre>
  {/if}
</section>

<style>
  .try-details {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
    padding: var(--space-m);
    border-radius: var(--radius);
    background: var(--color-raised);
  }

  .try-details__header {
    display: flex;
    align-items: center;
    gap: var(--space-s);
  }

  .try-details__title {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-family: var(--font-mono);
    font-size: var(--font-size-m);
    overflow-wrap: anywhere;
  }

  .try-details__body {
    max-height: 200px;
    margin: 0;
    overflow: auto;
    font-family: var(--font-mono);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .try-details__failure {
    margin: 0;
    color: var(--color-error);
  }
</style>
