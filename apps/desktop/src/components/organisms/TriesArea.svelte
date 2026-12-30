<script lang="ts">
  // Trying values: request, place and values on top, a row per value below.
  import Button from '../atoms/Button.svelte';
  import CollectionPicker from '../molecules/CollectionPicker.svelte';
  import RunModes from '../molecules/RunModes.svelte';
  import TriesTable from '../molecules/TriesTable.svelte';
  import TryDetails from '../molecules/TryDetails.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import { placeKey } from '../../lib/tries';
  import type { TryPlace, TryPlaceView } from '../../lib/types';
  import type { Workspace } from '../../lib/workspace/workspace.svelte';

  let { workspace }: { workspace: Workspace } = $props();

  /** Requests that change nothing on the server. */
  const READING = ['GET', 'HEAD', 'OPTIONS'];
  const KINDS: { kind: TryPlace['kind']; label: string }[] = [
    { kind: 'path', label: 'tries.place_path' },
    { kind: 'query', label: 'tries.place_query' },
    { kind: 'json', label: 'tries.place_json' },
    { kind: 'field', label: 'tries.place_field' },
    { kind: 'header', label: 'tries.place_header' },
    { kind: 'variable', label: 'tries.place_variable' },
  ];
  const LONGEST_CURRENT = 40;

  let tries = $derived(workspace.tries);
  let busy = $derived(tries.running !== null);
  let writes = $derived(tries.request && !READING.includes(tries.request.method));
  let groups = $derived(
    KINDS.map(({ kind, label }) => ({
      label,
      places: tries.places.filter(({ place }) => place.kind === kind),
    })).filter(({ places }) => places.length > 0),
  );

  function describe({ name, current }: TryPlaceView): string {
    if (!current) return name;
    const short = current.slice(0, LONGEST_CURRENT);
    return `${name} (${short}${short === current ? '' : '…'})`;
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void tries.start();
  }
</script>

{#snippet number(label: string, key: 'from' | 'to' | 'step' | 'delayMs')}
  <label class="tries-area__field">
    <span>{i18n.t(label)}</span>
    <input
      class="tries-area__input"
      inputmode="numeric"
      disabled={busy}
      bind:value={tries.form[key]}
    />
  </label>
{/snippet}

{#if tries.shown}
  <form class="tries-area" onsubmit={submit}>
    <header class="tries-area__header">
      <h2 class="tries-area__title">{i18n.t('tries.title', { name: tries.shown.name })}</h2>
      <RunModes chosen="try" onchoose={(mode) => void workspace.chooseRunMode(mode)} />
      <CollectionPicker
        collections={workspace.navigation.available}
        chosen={tries.shown.collectionId}
        onchoose={(id) => void workspace.chooseCollection(id)}
      />
      {#if busy}
        <Button onclick={() => void tries.cancel()}>{i18n.t('runner.cancel')}</Button>
      {:else}
        <Button type="submit" variant="primary">{i18n.t('tries.start')}</Button>
      {/if}
    </header>

    <div class="tries-area__form">
      <label class="tries-area__field">
        <span>{i18n.t('runner.request')}</span>
        <select
          class="tries-area__input"
          disabled={busy}
          bind:value={tries.form.requestId}
          onchange={() => void tries.loadPlaces()}
        >
          <option value="" disabled>{i18n.t('tries.choose_request')}</option>
          {#each tries.requests as request (request.id)}
            <option value={request.id}>{request.method} {request.path}</option>
          {/each}
        </select>
      </label>
      <label class="tries-area__field">
        <span>{i18n.t('tries.place')}</span>
        <select class="tries-area__input" disabled={busy} bind:value={tries.form.place}>
          {#each groups as { label, places } (label)}
            <optgroup label={i18n.t(label)}>
              {#each places as view (placeKey(view.place))}
                <option value={placeKey(view.place)}>{describe(view)}</option>
              {/each}
            </optgroup>
          {/each}
        </select>
      </label>
      <label class="tries-area__field">
        <span>{i18n.t('tries.values')}</span>
        <select class="tries-area__input" disabled={busy} bind:value={tries.form.kind}>
          <option value="range">{i18n.t('tries.kind_range')}</option>
          <option value="list">{i18n.t('tries.kind_list')}</option>
        </select>
      </label>
      {@render number('runner.delay', 'delayMs')}
      {#if tries.form.kind === 'range'}
        {@render number('tries.from', 'from')}
        {@render number('tries.to', 'to')}
        {@render number('tries.step', 'step')}
      {:else}
        <label class="tries-area__field tries-area__field--wide">
          <span>{i18n.t('tries.list')}</span>
          <textarea
            class="tries-area__input tries-area__input--list"
            rows="5"
            spellcheck="false"
            disabled={busy}
            bind:value={tries.form.list}></textarea>
        </label>
      {/if}
    </div>
    {#if tries.request && tries.places.length === 0 && !tries.error}
      <p class="tries-area__note">{i18n.t('tries.no_places')}</p>
    {/if}
    {#if writes}
      <p class="tries-area__note">{i18n.t('tries.writes')}</p>
    {/if}

    {#if tries.error}
      <p class="tries-area__error" role="alert">{i18n.text(tries.error)}</p>
    {/if}

    {#if busy || tries.finished}
      <div class="tries-area__header">
        <p class="tries-area__status" role="status">
          {i18n.t('runner.progress', {
            done: String(tries.entries.length),
            total: String(tries.total),
          })}
          {#if tries.notable > 0}
            · {i18n.t('tries.notable', { count: String(tries.notable) })}
          {/if}
          {#if tries.stopped === 'cancelled'}
            · {i18n.t('runner.stopped_cancelled')}
          {/if}
        </p>
        <label class="tries-area__check">
          <input type="checkbox" bind:checked={tries.onlyNotable} />
          {i18n.t('comparison.only_notable')}
        </label>
      </div>
      <TriesTable {tries} />
      {#if tries.selected}
        <TryDetails {tries} entry={tries.selected} />
      {:else}
        <p class="tries-area__note">{i18n.t('tries.choose_result')}</p>
      {/if}
    {:else}
      <p class="tries-area__note">{i18n.t('tries.intro')}</p>
    {/if}
  </form>
{/if}

<style>
  .tries-area {
    height: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: var(--space-m);
    padding: var(--space-l);
    overflow-y: auto;
  }

  .tries-area__header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-s) var(--space-m);
  }

  .tries-area__title {
    flex: 1;
    min-width: 160px;
    margin: 0;
    font-size: var(--font-size-l);
    overflow-wrap: anywhere;
  }

  .tries-area__status {
    flex: 1;
    margin: 0;
    color: var(--color-muted);
  }

  .tries-area__form {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-s) var(--space-m);
  }

  .tries-area__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-xs);
    min-width: 0;
    color: var(--color-muted);
  }

  .tries-area__field--wide {
    grid-column: 1 / -1;
  }

  .tries-area__check {
    display: flex;
    align-items: center;
    gap: var(--space-s);
  }

  .tries-area__input {
    height: var(--control-height);
    min-width: 0;
    padding: 0 var(--space-m);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-bg);
    color: var(--color-text);
  }

  .tries-area__input--list {
    height: auto;
    padding: var(--space-s) var(--space-m);
    font-family: var(--font-mono);
    resize: vertical;
  }

  .tries-area__note {
    margin: 0;
    color: var(--color-muted);
    line-height: 1.5;
  }

  .tries-area__error {
    margin: 0;
    color: var(--color-error);
  }
</style>
