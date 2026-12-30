<script lang="ts">
  // The results of a run: a row per request, a column per iteration.
  import MethodBadge from '../atoms/MethodBadge.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { RunEntry, RunnerState } from '../../lib/workspace/runner.svelte';

  let { runner }: { runner: RunnerState } = $props();

  let rows = $derived(runner.rows);
  let iterations = $derived(runner.iterations);

  function result({ result: { outcome } }: RunEntry): string {
    return outcome.kind === 'response'
      ? `${outcome.status} ${outcome.elapsedMs} ms`
      : i18n.t('runner.no_response');
  }
</script>

<div class="run-table">
  <table class="run-table__table" aria-label={i18n.t('runner.results')}>
    <thead>
      <tr>
        <th class="run-table__head run-table__request" scope="col">{i18n.t('runner.request')}</th>
        {#each iterations as number (number)}
          <th class="run-table__head" scope="col">
            {i18n.t('runner.iteration', { number: String(number) })}
          </th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row.requestId)}
        {@const name = row.path.join(' / ')}
        <tr>
          <th class="run-table__request" scope="row" title={name}>
            <span class="run-table__name">
              <MethodBadge method={row.method} />
              <span class="run-table__path">{name}</span>
            </span>
          </th>
          {#each iterations as number (number)}
            {@const entry = row.cells.get(number)}
            <td class="run-table__cell">
              {#if entry}
                {@const ok = runner.passed(entry)}
                <button
                  type="button"
                  class="run-table__result run-table__result--{ok ? 'passed' : 'failed'}"
                  class:run-table__result--selected={runner.selectedRun === entry.runId}
                  aria-pressed={runner.selectedRun === entry.runId}
                  title={i18n.t(ok ? 'runner.passed' : 'runner.failed')}
                  onclick={() => (runner.selectedRun = entry.runId)}
                >
                  {ok ? '✓' : '✗'}
                  {runner.repeating === entry.runId ? '…' : result(entry)}
                </button>
              {:else if runner.running !== null}
                <span class="run-table__waiting">{i18n.t('runner.waiting')}</span>
              {/if}
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .run-table {
    flex: 0 1 auto;
    min-height: 120px;
    overflow: auto;
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
  }

  .run-table__table {
    width: 100%;
    border-collapse: separate;
    border-spacing: 0;
    font-size: var(--font-size-s);
    text-align: left;
  }

  .run-table__head {
    position: sticky;
    top: 0;
    z-index: 1;
    padding: var(--space-s) var(--space-m);
    background: var(--color-raised);
    color: var(--color-muted);
    white-space: nowrap;
  }

  .run-table__request {
    position: sticky;
    left: 0;
    padding: var(--space-xs) var(--space-m);
    background: var(--color-surface);
    font-weight: 500;
  }

  .run-table__head.run-table__request {
    z-index: 2;
    background: var(--color-raised);
  }

  .run-table__name {
    display: flex;
    align-items: center;
    max-width: 340px;
  }

  .run-table__path {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .run-table__request,
  .run-table__cell {
    border-bottom: 1px solid var(--color-border);
  }

  .run-table__cell {
    padding: var(--space-xs) var(--space-s);
    white-space: nowrap;
  }

  .run-table__result {
    padding: 2px var(--space-s);
    border: 1px solid transparent;
    border-radius: 6px;
    background: none;
    font: inherit;
    cursor: pointer;
  }

  .run-table__result--passed {
    color: var(--color-success);
  }

  .run-table__result--failed {
    background: var(--color-error-bg);
    color: var(--color-error);
  }

  .run-table__result:hover,
  .run-table__result--selected {
    border-color: currentColor;
  }

  .run-table__waiting {
    padding: 0 var(--space-s);
    color: var(--color-muted);
  }
</style>
