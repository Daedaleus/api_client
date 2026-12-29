<script lang="ts">
  import MethodBadge from '../atoms/MethodBadge.svelte';
  import Palette from '../molecules/Palette.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import { searchRequests, type SearchHit } from '../../lib/search';
  import type { Workspace } from '../../lib/workspace/workspace.svelte';

  let { workspace }: { workspace: Workspace } = $props();

  let query = $state('');

  let hits = $derived(searchRequests(workspace.collections.collections, query));

  // A new search starts empty.
  $effect(() => {
    if (workspace.searching) query = '';
  });

  function open(hit: SearchHit) {
    workspace.searching = false;
    void workspace.openRequest(hit.collectionId, hit.request.id);
  }
</script>

{#if workspace.searching}
  <Palette
    title={i18n.t('search.title')}
    placeholder={i18n.t('search.placeholder')}
    items={hits}
    key={(hit) => hit.request.id}
    note={query.trim() !== '' && hits.length === 0 ? i18n.t('search.none') : null}
    bind:query
    onpick={open}
    onclose={() => (workspace.searching = false)}
  >
    {#snippet row(hit)}
      <MethodBadge method={hit.request.method} />
      <span class="quick-search__name">{hit.request.name}</span>
      <span class="quick-search__path">{hit.path}</span>
    {/snippet}
  </Palette>
{/if}

<style>
  .quick-search__name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .quick-search__path {
    grid-column: 2;
    font-size: var(--font-size-s);
    color: var(--color-muted);
  }
</style>
