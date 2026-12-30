<script lang="ts">
  // One result of a comparison: what the role should get, and its response.
  import Button from '../atoms/Button.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import {
    type ComparisonEntry,
    type ComparisonState,
  } from '../../lib/workspace/comparison.svelte';

  let {
    comparison,
    entry,
    role,
  }: { comparison: ComparisonState; entry: ComparisonEntry; role: string } = $props();

  let { result } = $derived(entry);
  let expected = $derived(String(comparison.expected(entry) ?? ''));
</script>

<section class="comparison-details" aria-label={i18n.t('runner.details')}>
  <header class="comparison-details__row">
    <h3 class="comparison-details__title">{result.path.join(' / ')} · {role}</h3>
    <Button onclick={() => void comparison.openEntry(entry)}>{i18n.t('runner.open')}</Button>
  </header>
  {#if result.outcome.kind === 'failed'}
    <p class="comparison-details__failure">{i18n.text(result.outcome.error)}</p>
  {/if}
  {#if !entry.before}
    <div class="comparison-details__row">
      <label class="comparison-details__field">
        {i18n.t('comparison.expected_status')}
        <input
          class="comparison-details__input"
          inputmode="numeric"
          placeholder={i18n.t('comparison.any')}
          bind:value={expected}
        />
      </label>
      <Button onclick={() => void comparison.expect(entry, expected)}>
        {i18n.t('comparison.save_expected')}
      </Button>
      <span class="comparison-details__note">{i18n.t('comparison.expected_note')}</span>
    </div>
  {/if}
</section>

<style>
  .comparison-details {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
    padding: var(--space-m);
    border-radius: var(--radius);
    background: var(--color-raised);
  }

  .comparison-details__row,
  .comparison-details__field {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-s);
  }

  .comparison-details__title {
    flex: 1;
    min-width: 160px;
    margin: 0;
    font-size: var(--font-size-m);
    overflow-wrap: anywhere;
  }

  .comparison-details__input {
    width: 90px;
    height: var(--control-height);
    padding: 0 var(--space-m);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-bg);
    color: var(--color-text);
  }

  .comparison-details__note {
    color: var(--color-muted);
  }

  .comparison-details__failure {
    margin: 0;
    color: var(--color-error);
  }
</style>
