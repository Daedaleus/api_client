<script lang="ts">
  // The answers of a comparison: a row per request, a column per role.
  import EnvironmentDot from '../atoms/EnvironmentDot.svelte';
  import MethodBadge from '../atoms/MethodBadge.svelte';
  import { environmentColor, environmentPath } from '../../lib/environment-tree';
  import { formatBytes } from '../../lib/format';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { EnvironmentDraft } from '../../lib/types';
  import {
    type ComparisonEntry,
    type ComparisonState,
    statusOf,
  } from '../../lib/workspace/comparison.svelte';

  let {
    comparison,
    environments,
  }: { comparison: ComparisonState; environments: EnvironmentDraft[] } = $props();

  let rows = $derived(comparison.rows);

  function size({ outcome }: ComparisonEntry): string {
    return outcome.kind === 'completed' ? formatBytes(outcome.sizeBytes) : '';
  }

  /** How a result looks: right or wrong if something is expected, else allowed or not. */
  function look(entry: ComparisonEntry): string {
    const verdict = comparison.verdict(entry);
    if (verdict !== null) return verdict ? 'expected' : 'unexpected';
    const status = statusOf(entry);
    if (status === null || status >= 500) return 'unexpected';
    return status < 400 ? 'allowed' : 'denied';
  }

  function title(entry: ComparisonEntry): string {
    const verdict = comparison.verdict(entry);
    if (verdict === null) return i18n.t('comparison.nothing_expected');
    if (verdict) return i18n.t('comparison.as_expected');
    return i18n.t('comparison.expected', { status: String(comparison.expected(entry)) });
  }
</script>

<div class="comparison-table">
  <table class="comparison-table__table" aria-label={i18n.t('comparison.results')}>
    <thead>
      <tr>
        <th class="comparison-table__head comparison-table__request" scope="col">
          {i18n.t('runner.request')}
        </th>
        {#each comparison.columns as id (id)}
          <th class="comparison-table__head" scope="col">
            <span class="comparison-table__role">
              <EnvironmentDot color={environmentColor(environments, id)} />
              {environmentPath(environments, id)}
            </span>
          </th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row.requestId)}
        {@const name = row.path.join(' / ')}
        <tr>
          <th class="comparison-table__request" scope="row" title={name}>
            <span class="comparison-table__name">
              <MethodBadge method={row.method} />
              <span class="comparison-table__path">{name}</span>
              {#if row.before}
                <span class="comparison-table__tag">{i18n.t('comparison.sent_first')}</span>
              {:else if comparison.differs(row)}
                <span class="comparison-table__tag comparison-table__tag--differs">
                  {i18n.t('comparison.differs')}
                </span>
              {/if}
            </span>
          </th>
          {#each comparison.columns as id (id)}
            {@const entry = row.cells.get(id)}
            <td class="comparison-table__cell">
              {#if entry}
                {@const verdict = comparison.verdict(entry)}
                <button
                  type="button"
                  class="comparison-table__result comparison-table__result--{look(entry)}"
                  class:comparison-table__result--selected={comparison.selectedRun === entry.runId}
                  aria-pressed={comparison.selectedRun === entry.runId}
                  title={title(entry)}
                  onclick={() => (comparison.selectedRun = entry.runId)}
                >
                  {verdict === null ? '' : verdict ? '✓' : '✗'}
                  {statusOf(entry) ?? i18n.t('runner.no_response')}
                  <span class="comparison-table__size">{size(entry)}</span>
                  {#if verdict === false}
                    <span>· {title(entry)}</span>
                  {/if}
                </button>
              {:else if comparison.running !== null}
                <span class="comparison-table__waiting">{i18n.t('runner.waiting')}</span>
              {/if}
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .comparison-table {
    flex: 0 1 auto;
    min-height: 120px;
    overflow: auto;
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
  }

  .comparison-table__table {
    width: 100%;
    border-collapse: separate;
    border-spacing: 0;
    font-size: var(--font-size-s);
    text-align: left;
  }

  .comparison-table__head {
    position: sticky;
    top: 0;
    z-index: 1;
    padding: var(--space-s) var(--space-m);
    background: var(--color-raised);
    color: var(--color-muted);
    white-space: nowrap;
  }

  .comparison-table__role,
  .comparison-table__name {
    display: flex;
    align-items: center;
    gap: var(--space-xs);
  }

  .comparison-table__request {
    position: sticky;
    left: 0;
    padding: var(--space-xs) var(--space-m);
    background: var(--color-surface);
    font-weight: 500;
  }

  .comparison-table__head.comparison-table__request {
    z-index: 2;
    background: var(--color-raised);
  }

  .comparison-table__name {
    max-width: 380px;
  }

  .comparison-table__path {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .comparison-table__tag {
    flex: none;
    padding: 0 var(--space-xs);
    border-radius: 4px;
    background: var(--color-raised);
    color: var(--color-muted);
    font-weight: 400;
  }

  .comparison-table__tag--differs {
    color: var(--color-text);
  }

  .comparison-table__request,
  .comparison-table__cell {
    border-bottom: 1px solid var(--color-border);
  }

  .comparison-table__cell {
    padding: var(--space-xs) var(--space-s);
    white-space: nowrap;
  }

  .comparison-table__result {
    padding: 2px var(--space-s);
    border: 1px solid transparent;
    border-radius: 6px;
    background: none;
    color: var(--color-text);
    font: inherit;
    cursor: pointer;
  }

  .comparison-table__result--allowed,
  .comparison-table__result--expected {
    color: var(--color-success);
  }

  .comparison-table__result--denied {
    color: var(--color-muted);
  }

  .comparison-table__result--unexpected {
    background: var(--color-error-bg);
    color: var(--color-error);
  }

  .comparison-table__result:hover,
  .comparison-table__result--selected {
    border-color: currentColor;
  }

  .comparison-table__size,
  .comparison-table__waiting {
    color: var(--color-muted);
  }

  .comparison-table__waiting {
    padding: 0 var(--space-s);
  }
</style>
