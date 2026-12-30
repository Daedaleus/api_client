<script lang="ts">
  // Which collection an area is about; nothing to choose with only one.
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { CollectionView } from '../../lib/types';

  interface Props {
    collections: CollectionView[];
    /** The id of the one shown. */
    chosen: string;
    onchoose: (collectionId: string) => void;
  }

  let { collections, chosen, onchoose }: Props = $props();
</script>

{#if collections.length > 1}
  <select
    class="collection-picker"
    aria-label={i18n.t('header.collection')}
    title={i18n.t('header.collection')}
    value={chosen}
    onchange={(event) => onchoose(event.currentTarget.value)}
  >
    {#each collections as collection (collection.id)}
      <option value={collection.id}>{collection.name}</option>
    {/each}
  </select>
{/if}

<style>
  .collection-picker {
    height: 32px;
    max-width: 240px;
    padding: 0 var(--space-s);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-raised);
    color: var(--color-text);
    font-weight: 600;
  }
</style>
