<script lang="ts" generics="T">
  import { onMount, type Snippet } from 'svelte';

  interface Props {
    /** Accessible name of the dialog and its field. */
    title: string;
    placeholder: string;
    /** What the field filters by; the caller does the filtering. */
    query: string;
    items: readonly T[];
    /** Identifies an item in the list. */
    key: (item: T) => string;
    /** Shown instead of or above the list, e.g. that nothing was found. */
    note?: string | null;
    onpick: (item: T) => void;
    onclose: () => void;
    /** Anything else above the list, e.g. an error. */
    message?: Snippet;
    /** The content of a row (a grid with two columns). */
    row: Snippet<[T]>;
  }

  let {
    title,
    placeholder,
    query = $bindable(),
    items,
    key,
    note = null,
    onpick,
    onclose,
    message,
    row,
  }: Props = $props();

  let selected = $state(0);
  let input = $state<HTMLInputElement | null>(null);
  let list = $state<HTMLUListElement | null>(null);

  onMount(() => input?.focus());

  // The selection stays on an item while the list changes.
  $effect(() => {
    if (selected >= items.length) selected = Math.max(0, items.length - 1);
  });

  function select(index: number) {
    selected = Math.max(0, Math.min(index, items.length - 1));
    list?.children[selected]?.scrollIntoView?.({ block: 'nearest' });
  }

  function keydown(event: KeyboardEvent) {
    switch (event.key) {
      case 'ArrowDown':
        select(selected + 1);
        break;
      case 'ArrowUp':
        select(selected - 1);
        break;
      case 'Enter': {
        const item = items[selected];
        if (item !== undefined) onpick(item);
        break;
      }
      case 'Escape':
        onclose();
        break;
      default:
        return;
    }
    event.preventDefault();
  }
</script>

<div class="palette" role="presentation" onclick={onclose}>
  <div
    class="palette__dialog"
    role="dialog"
    aria-modal="true"
    aria-label={title}
    tabindex="-1"
    onclick={(event) => event.stopPropagation()}
    onkeydown={keydown}
  >
    <input
      class="palette__input"
      type="search"
      spellcheck="false"
      autocomplete="off"
      role="combobox"
      aria-expanded={items.length > 0}
      aria-controls="palette-results"
      aria-activedescendant={items.length > 0 ? `palette-hit-${selected}` : undefined}
      aria-label={title}
      {placeholder}
      bind:value={query}
      bind:this={input}
      oninput={() => (selected = 0)}
    />
    {@render message?.()}
    {#if note}
      <p class="palette__note" role="status">{note}</p>
    {/if}
    <ul id="palette-results" class="palette__results" role="listbox" bind:this={list}>
      {#each items as item, index (key(item))}
        <li
          id="palette-hit-{index}"
          class="palette__hit"
          class:palette__hit--selected={index === selected}
          role="option"
          aria-selected={index === selected}
          onclick={() => onpick(item)}
          onkeydown={() => {}}
          onpointermove={() => (selected = index)}
        >
          {@render row(item)}
        </li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .palette {
    position: fixed;
    inset: 0;
    z-index: 6;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 12vh;
    background: rgba(0, 0, 0, 0.35);
  }

  .palette__dialog {
    width: min(560px, calc(100% - 2 * var(--space-l)));
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
    padding: var(--space-m);
    border-radius: var(--radius);
    background: var(--color-surface);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.35);
  }

  .palette__input {
    height: var(--control-height);
    padding: 0 var(--space-s);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-bg);
    color: var(--color-text);
    font: inherit;
  }

  .palette__note {
    margin: 0;
    color: var(--color-muted);
  }

  .palette__results {
    max-height: 50vh;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  .palette__hit {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 2px var(--space-s);
    align-items: center;
    padding: var(--space-xs) var(--space-s);
    border-radius: var(--radius);
    cursor: pointer;
  }

  .palette__hit--selected {
    background: var(--color-raised);
  }
</style>
