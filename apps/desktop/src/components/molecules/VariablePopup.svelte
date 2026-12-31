<script lang="ts">
  // What the variables of a field stand for, shown while the mouse is on it.
  import { describeVariable } from '../../lib/variable-text';
  import type { VariableInfo } from '../../lib/variables';

  interface Props {
    variables: { name: string; info: VariableInfo | null }[];
    /** The field it belongs to. */
    field: DOMRect;
  }

  let { variables, field }: Props = $props();

  /** Below the field, or above it where there is more room. */
  let isBelow = $derived(field.bottom < window.innerHeight * 0.6);
</script>

<div
  class="variable-popup"
  role="tooltip"
  style:left="{Math.max(0, Math.min(field.left, window.innerWidth - 480))}px"
  style:top={isBelow ? `${field.bottom + 4}px` : undefined}
  style:bottom={isBelow ? undefined : `${window.innerHeight - field.top + 4}px`}
>
  {#each variables as { name, info } (name)}
    {@const [, value, source] = describeVariable(name, info)}
    <div class="variable-popup__variable">
      <span class="variable-popup__name">{name}</span>
      <span class="variable-popup__source">{source}</span>
      <span class="variable-popup__value" class:variable-popup__value--unknown={!info}>
        {value}
      </span>
    </div>
  {/each}
</div>

<style>
  .variable-popup {
    position: fixed;
    z-index: 8;
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
    box-sizing: border-box;
    min-width: 220px;
    max-width: 480px;
    max-height: 40vh;
    padding: var(--space-s) var(--space-m);
    overflow: hidden;
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-surface);
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.25);
    font-size: var(--font-size-s);
    pointer-events: none;
  }

  .variable-popup__variable {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0 var(--space-m);
  }

  .variable-popup__name {
    font-family: var(--font-mono);
    font-weight: 600;
  }

  .variable-popup__source {
    color: var(--color-muted);
    text-align: right;
  }

  .variable-popup__value {
    grid-column: 1 / -1;
    display: -webkit-box;
    overflow: hidden;
    overflow-wrap: anywhere;
    font-family: var(--font-mono);
    line-clamp: 5;
    -webkit-line-clamp: 5;
    -webkit-box-orient: vertical;
  }

  .variable-popup__value--unknown {
    color: var(--color-error);
  }
</style>
