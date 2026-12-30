<script lang="ts">
  // The answers per tried value; what is unlike the others is marked.
  import { formatBytes, formatDuration } from '../../lib/format';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { TriesState } from '../../lib/workspace/tries.svelte';

  let { tries }: { tries: TriesState } = $props();
</script>

{#snippet cell(text: string, notable: boolean)}
  <td
    class="tries-table__cell"
    class:tries-table__cell--notable={notable}
    title={notable ? i18n.t('tries.unlike_others') : undefined}
  >
    {#if notable}<span class="tries-table__mark">●</span>{/if}{text}
  </td>
{/snippet}

<div class="tries-table">
  <table class="tries-table__table" aria-label={i18n.t('tries.results')}>
    <thead>
      <tr>
        <th class="tries-table__head" scope="col">{i18n.t('tries.value')}</th>
        <th class="tries-table__head" scope="col">{i18n.t('tries.status')}</th>
        <th class="tries-table__head" scope="col">{i18n.t('tries.size')}</th>
        <th class="tries-table__head" scope="col">{i18n.t('tries.time')}</th>
      </tr>
    </thead>
    <tbody>
      {#each tries.rows as { entry, measured, outlier } (entry.runId)}
        {@const selected = tries.selectedRun === entry.runId}
        <tr class="tries-table__row" class:tries-table__row--selected={selected}>
          <th class="tries-table__cell" scope="row">
            <button
              type="button"
              class="tries-table__value"
              aria-pressed={selected}
              onclick={() => (tries.selectedRun = entry.runId)}
            >
              {entry.value}
            </button>
          </th>
          {@render cell(
            measured.status === null ? i18n.t('runner.no_response') : String(measured.status),
            outlier.status,
          )}
          {@render cell(
            measured.status === null ? '' : formatBytes(measured.sizeBytes),
            outlier.size,
          )}
          {@render cell(
            measured.status === null ? '' : formatDuration(measured.elapsedMs),
            outlier.time,
          )}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .tries-table {
    flex: 1 1 auto;
    min-height: 160px;
    overflow: auto;
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
  }

  .tries-table__table {
    width: 100%;
    border-collapse: collapse;
  }

  .tries-table__head {
    position: sticky;
    top: 0;
    padding: var(--space-s) var(--space-m);
    background: var(--color-raised);
    color: var(--color-muted);
    font-weight: normal;
    text-align: left;
  }

  .tries-table__row--selected {
    background: var(--color-raised);
  }

  .tries-table__cell {
    padding: var(--space-xs) var(--space-m);
    border-top: 1px solid var(--color-border);
    color: var(--color-muted);
    font-weight: normal;
    text-align: left;
    white-space: nowrap;
  }

  .tries-table__cell--notable {
    color: var(--color-text);
    font-weight: 600;
  }

  .tries-table__mark {
    margin-right: var(--space-xs);
    color: var(--color-accent);
  }

  .tries-table__value {
    max-width: 480px;
    overflow: hidden;
    padding: 0;
    border: none;
    background: none;
    color: var(--color-text);
    font-family: var(--font-mono);
    font-size: inherit;
    text-align: left;
    text-overflow: ellipsis;
    white-space: pre;
    cursor: pointer;
  }
</style>
