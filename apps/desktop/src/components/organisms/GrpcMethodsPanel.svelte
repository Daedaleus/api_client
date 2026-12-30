<script lang="ts">
  // The methods of a gRPC server, next to the request: choosing one completes
  // its URL, and the list stays for the next one.
  import { onMount } from 'svelte';

  import IconButton from '../atoms/IconButton.svelte';
  import Alert from '../molecules/Alert.svelte';
  import { schemaSource, searchMethods } from '../../lib/grpc';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { GrpcMethod } from '../../lib/types';
  import type { GrpcMethodsState } from '../../lib/workspace/grpc-methods.svelte';

  let { grpc }: { grpc: GrpcMethodsState } = $props();

  let query = $state('');
  let input = $state<HTMLInputElement>();
  let found = $derived(searchMethods(grpc.methods ?? [], query));
  let source = $derived(schemaSource(grpc.methods ?? []));
  let note = $derived.by(() => {
    if (grpc.error) return null;
    if (grpc.methods === null) return i18n.t('grpc.loading');
    return found.length === 0 ? i18n.t('grpc.none') : null;
  });

  onMount(() => input?.focus());

  function kind(method: GrpcMethod): string {
    if (method.takesStream && method.givesStream) return i18n.t('grpc.stream_both');
    if (method.takesStream) return i18n.t('grpc.stream_client');
    return i18n.t(method.givesStream ? 'grpc.stream_server' : 'grpc.unary');
  }

  function keydown(event: KeyboardEvent) {
    const [first] = found;
    if (event.key === 'Escape') grpc.close();
    else if (event.key === 'Enter' && first) grpc.choose(first);
  }
</script>

<aside class="grpc-methods" aria-label={i18n.t('grpc.choose')}>
  <header class="grpc-methods__header">
    <h3 class="grpc-methods__title">{i18n.t('grpc.title')}</h3>
    {#if source}
      <span class="grpc-methods__source">{i18n.t(`grpc.schema_${source}`)}</span>
    {/if}
    <IconButton icon="close" label={i18n.t('grpc.close')} onclick={() => grpc.close()} />
  </header>
  <input
    class="grpc-methods__filter"
    type="search"
    spellcheck="false"
    autocomplete="off"
    aria-label={i18n.t('grpc.filter')}
    placeholder={i18n.t('grpc.filter')}
    onkeydown={keydown}
    bind:value={query}
    bind:this={input}
  />
  {#if grpc.error}<Alert text={grpc.error} />{/if}
  {#if note}
    <p class="grpc-methods__note" role="status">{note}</p>
  {/if}
  <ul class="grpc-methods__list">
    {#each found as method (`${method.service}/${method.name}`)}
      {@const current = grpc.isCurrent(method)}
      <li>
        <button
          type="button"
          class="grpc-methods__method"
          class:grpc-methods__method--current={current}
          aria-current={current ? 'true' : undefined}
          onclick={() => grpc.choose(method)}
        >
          <span class="grpc-methods__name">{method.name}</span>
          <span class="grpc-methods__kind">{kind(method)}</span>
          <span class="grpc-methods__service">{method.service}</span>
        </button>
      </li>
    {/each}
  </ul>
</aside>

<style>
  .grpc-methods {
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
    padding: var(--space-l);
    background: var(--color-surface);
    border-left: 1px solid var(--color-border);
  }

  .grpc-methods__header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-s);
  }

  .grpc-methods__title {
    flex: 1;
    margin: 0;
    font-size: var(--font-size-l);
  }

  .grpc-methods__source {
    padding: 2px var(--space-s);
    border-radius: 6px;
    background: var(--color-raised);
    color: var(--color-link);
    font-size: var(--font-size-s);
    font-weight: 600;
  }

  .grpc-methods__filter {
    height: var(--control-height);
    padding: 0 var(--space-s);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-bg);
  }

  .grpc-methods__note {
    margin: 0;
    color: var(--color-muted);
  }

  .grpc-methods__list {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  .grpc-methods__method {
    width: 100%;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px var(--space-s);
    align-items: center;
    padding: var(--space-s);
    border: none;
    border-radius: var(--radius);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .grpc-methods__method:hover,
  .grpc-methods__method--current {
    background: var(--color-raised);
  }

  .grpc-methods__method--current {
    box-shadow: inset 2px 0 0 var(--color-accent);
  }

  .grpc-methods__name {
    overflow-wrap: anywhere;
    font-family: var(--font-mono);
  }

  .grpc-methods__kind,
  .grpc-methods__service {
    color: var(--color-muted);
    font-size: var(--font-size-s);
  }

  .grpc-methods__service {
    grid-column: 1 / -1;
    overflow-wrap: anywhere;
  }
</style>
