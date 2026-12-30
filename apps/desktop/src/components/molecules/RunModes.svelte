<script lang="ts">
  // What the runs area does: send one after another, or compare roles.
  import { i18n } from '../../lib/i18n/i18n.svelte';

  let { comparing, onchoose }: { comparing: boolean; onchoose: (comparing: boolean) => void } =
    $props();

  const modes = [
    { comparing: false, label: 'runner.mode_run' },
    { comparing: true, label: 'runner.mode_compare' },
  ];
</script>

<div class="run-modes" role="group" aria-label={i18n.t('runner.mode')}>
  {#each modes as mode (mode.label)}
    <button
      type="button"
      class="run-modes__mode"
      class:run-modes__mode--active={mode.comparing === comparing}
      aria-pressed={mode.comparing === comparing}
      onclick={() => onchoose(mode.comparing)}
    >
      {i18n.t(mode.label)}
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
