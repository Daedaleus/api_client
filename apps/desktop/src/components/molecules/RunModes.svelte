<script lang="ts">
  // What the runs area does: send one after another, compare roles or try values.
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { RunMode } from '../../lib/workspace/runner.svelte';

  let { chosen, onchoose }: { chosen: RunMode; onchoose: (mode: RunMode) => void } = $props();

  const modes: { mode: RunMode; label: string }[] = [
    { mode: 'run', label: 'runner.mode_run' },
    { mode: 'compare', label: 'runner.mode_compare' },
    { mode: 'try', label: 'runner.mode_try' },
  ];
</script>

<div class="run-modes" role="group" aria-label={i18n.t('runner.mode')}>
  {#each modes as { mode, label } (mode)}
    <button
      type="button"
      class="run-modes__mode"
      class:run-modes__mode--active={mode === chosen}
      aria-pressed={mode === chosen}
      onclick={() => onchoose(mode)}
    >
      {i18n.t(label)}
    </button>
  {/each}
</div>

<style>
  .run-modes {
    display: flex;
    gap: 2px;
    padding: 2px;
    border-radius: var(--radius);
    background: var(--color-raised);
  }

  .run-modes__mode {
    height: calc(var(--control-height) - 4px);
    padding: 0 var(--space-m);
    border: none;
    border-radius: calc(var(--radius) - 2px);
    background: none;
    color: var(--color-muted);
    font: inherit;
    cursor: pointer;
  }

  .run-modes__mode--active {
    background: var(--color-surface);
    color: var(--color-text);
  }
</style>
