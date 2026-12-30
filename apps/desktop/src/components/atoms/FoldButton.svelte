<script lang="ts">
  // The arrow in front of something in the tree that folds and unfolds.
  import Icon from './Icon.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';

  let { name, open, onclick }: { name: string; open: boolean; onclick: () => void } = $props();
</script>

<button
  type="button"
  class="fold-button"
  class:fold-button--open={open}
  aria-label={i18n.t('tree.fold', { name })}
  aria-expanded={open}
  {onclick}
>
  <Icon name="chevron" size={12} />
</button>

<style>
  .fold-button {
    display: inline-flex;
    flex: none;
    padding: 6px;
    border: 0;
    background: transparent;
    color: var(--color-muted);
    cursor: pointer;
    transition: transform 0.1s;
  }

  .fold-button--open {
    transform: rotate(90deg);
  }
</style>
