<script lang="ts">
  import Alert from '../molecules/Alert.svelte';
  import Palette from '../molecules/Palette.svelte';
  import { searchMethods } from '../../lib/grpc';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { GrpcMethod } from '../../lib/types';
  import type { GrpcMethodsState } from '../../lib/workspace/grpc-methods.svelte';

  let { grpc }: { grpc: GrpcMethodsState } = $props();

  let query = $state('');
  let found = $derived(searchMethods(grpc.methods ?? [], query));
  let note = $derived.by(() => {
    if (grpc.error) return null;
    if (grpc.methods === null) return i18n.t('grpc.loading');
    return found.length === 0 ? i18n.t('grpc.none') : null;
  });

  // Every list starts without a filter.
  $effect(() => {
    if (grpc.tab) query = '';
  });

  function kind(method: GrpcMethod): string {
    if (method.takesStream && method.givesStream) return i18n.t('grpc.stream_both');
    if (method.takesStream) return i18n.t('grpc.stream_client');
    return method.givesStream ? i18n.t('grpc.stream_server') : '';
  }
</script>

{#if grpc.tab}
  <Palette
    title={i18n.t('grpc.choose')}
    placeholder={i18n.t('grpc.filter')}
    items={found}
    key={(method) => `${method.service}/${method.name}`}
    {note}
    bind:query
    onpick={(method) => grpc.choose(method)}
    onclose={() => grpc.close()}
  >
    {#snippet message()}
      {#if grpc.error}<Alert text={grpc.error} />{/if}
    {/snippet}
    {#snippet row(method)}
      <span class="grpc-methods__name">{method.name}</span>
      <span class="grpc-methods__kind">{kind(method)}</span>
      <span class="grpc-methods__service">{method.service}</span>
    {/snippet}
  </Palette>
{/if}

<style>
  .grpc-methods__name {
    overflow-wrap: anywhere;
    font-family: var(--font-mono);
  }

  .grpc-methods__kind {
    justify-self: end;
    font-size: var(--font-size-s);
    color: var(--color-muted);
  }

  .grpc-methods__service {
    grid-column: 1 / -1;
    overflow-wrap: anywhere;
    font-size: var(--font-size-s);
    color: var(--color-muted);
  }
</style>
