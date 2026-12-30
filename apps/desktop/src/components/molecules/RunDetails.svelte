<script lang="ts">
  // One result of a run: its tests, and what can be done with it.
  import Button from '../atoms/Button.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { RunEntry, RunnerState } from '../../lib/workspace/runner.svelte';

  let { runner, entry }: { runner: RunnerState; entry: RunEntry } = $props();

  let { result } = $derived(entry);
</script>

<section class="run-details" aria-label={i18n.t('runner.details')}>
  <header class="run-details__header">
    <h3 class="run-details__title">
      {result.path.join(' / ')} · {i18n.t('runner.iteration', { number: String(result.iteration) })}
    </h3>
    <Button disabled={runner.running !== null} onclick={() => void runner.repeat(entry)}>
      {i18n.t('runner.repeat')}
    </Button>
    <Button onclick={() => void runner.openEntry(entry)}>{i18n.t('runner.open')}</Button>
  </header>
  {#if result.outcome.kind === 'failed'}
    <p class="run-details__failure">{i18n.text(result.outcome.error)}</p>
  {/if}
  {#if result.tests.length > 0}
    <ul class="run-details__tests">
      {#each result.tests as test, index (index)}
        <li class:run-details__failure={!test.passed}>
          {test.passed ? '✓' : '✗'}
          {test.name}{test.message ? `: ${test.message}` : ''}
        </li>
      {/each}
    </ul>
  {:else if result.outcome.kind === 'response'}
    <p class="run-details__note">{i18n.t('runner.no_tests')}</p>
  {/if}
</section>

<style>
  .run-details {
    flex: none;
    max-height: 40%;
    padding: var(--space-m);
    overflow-y: auto;
    border-radius: var(--radius);
    background: var(--color-raised);
  }

  .run-details__header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-s);
  }

  .run-details__title {
    flex: 1;
    min-width: 160px;
    margin: 0;
    font-size: var(--font-size-m);
    overflow-wrap: anywhere;
  }

  .run-details__tests {
    margin: var(--space-s) 0 0;
    padding: 0;
    list-style: none;
    font-size: var(--font-size-s);
    line-height: 1.6;
    overflow-wrap: anywhere;
  }

  .run-details__failure {
    color: var(--color-error);
  }

  .run-details__note {
    margin: var(--space-s) 0 0;
    color: var(--color-muted);
  }
</style>
