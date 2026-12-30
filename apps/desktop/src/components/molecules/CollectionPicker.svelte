<script lang="ts">
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { CollectionView } from '../../lib/types';

  interface Props {
    collections: CollectionView[];
    /** The chosen collection's id, `null` for all. */
    chosen: string | null;
    onchoose: (collectionId: string | null) => void;
  }

  let { collections, chosen, onchoose }: Props = $props();

  /** Value of the "all collections" option (ids are never empty). */
  const ALL = '';
</script>

<select
  class="collection-picker"
  aria-label={i18n.t('header.collection')}
  title={i18n.t('header.collection')}
  value={chosen ?? ALL}
  onchange={(event) => {
    const { value } = event.currentTarget;
    onchoose(value === ALL ? null : value);
  }}
>
  <option value={ALL}>{i18n.t('header.all_collections')}</option>
  {#each collections as collection (collection.id)}
    <option value={collection.id}>{collection.name}</option>
  {/each}
</select>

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
