<script lang="ts">
  // Comparing roles: who to send as on top, the answers as a table of
  // requests and roles, the chosen answer below.
  import Button from '../atoms/Button.svelte';
  import EnvironmentDot from '../atoms/EnvironmentDot.svelte';
  import CollectionPicker from '../molecules/CollectionPicker.svelte';
  import ComparisonDetails from '../molecules/ComparisonDetails.svelte';
  import ComparisonTable from '../molecules/ComparisonTable.svelte';
  import RunModes from '../molecules/RunModes.svelte';
  import { environmentColor, environmentPath } from '../../lib/environment-tree';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import { flatItems } from '../../lib/workspace/comparison.svelte';
  import type { Workspace } from '../../lib/workspace/workspace.svelte';

  let { workspace }: { workspace: Workspace } = $props();

  let comparison = $derived(workspace.comparison);
  let busy = $derived(comparison.running !== null);
  let collection = $derived(workspace.collections.find(comparison.shown?.collectionId ?? ''));
  let environments = $derived(collection?.environments ?? []);
  let items = $derived(flatItems(collection?.items ?? []));

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void comparison.start();
  }
</script>

{#if comparison.shown}
  <form class="comparison-area" onsubmit={submit}>
    <header class="comparison-area__header">
      <h2 class="comparison-area__title">
        {i18n.t('comparison.title', { name: comparison.shown.name })}
      </h2>
      <RunModes comparing onchoose={(comparing) => void workspace.chooseRunMode(comparing)} />
      <CollectionPicker
        collections={workspace.navigation.available}
        chosen={comparison.shown.collectionId}
        onchoose={(id) => void workspace.chooseCollection(id)}
      />
      {#if busy}
        <Button onclick={() => void comparison.cancel()}>{i18n.t('runner.cancel')}</Button>
      {:else}
        <Button type="submit" variant="primary">{i18n.t('comparison.start')}</Button>
      {/if}
    </header>

    <fieldset class="comparison-area__roles" disabled={busy}>
      <legend class="comparison-area__legend">{i18n.t('comparison.roles')}</legend>
      {#each environments as { id } (id)}
        <label class="comparison-area__check">
          <input
            type="checkbox"
            checked={comparison.form.environmentIds.includes(id)}
            onchange={() => comparison.toggle(id)}
          />
          <EnvironmentDot color={environmentColor(environments, id)} />
          {environmentPath(environments, id)}
        </label>
      {:else}
        <span class="comparison-area__note">{i18n.t('comparison.no_environments')}</span>
      {/each}
    </fieldset>

    <div class="comparison-area__form">
      <label class="comparison-area__field">
        <span>{i18n.t('comparison.before')}</span>
        <select
          class="comparison-area__input"
          disabled={busy}
          bind:value={comparison.form.beforeId}
        >
          <option value="">{i18n.t('comparison.before_none')}</option>
          {#each items as item (item.id)}
            <option value={item.id}>{item.path}</option>
          {/each}
        </select>
      </label>
      <label class="comparison-area__field">
        <span>{i18n.t('runner.delay')}</span>
        <input
          class="comparison-area__input"
          inputmode="numeric"
          disabled={busy}
          bind:value={comparison.form.delayMs}
        />
      </label>
      <label class="comparison-area__check">
        <input type="checkbox" disabled={busy} bind:checked={comparison.form.readOnly} />
        {i18n.t('comparison.read_only')}
      </label>
      {#if !comparison.form.readOnly}
        <p class="comparison-area__note">{i18n.t('comparison.writes')}</p>
      {/if}
    </div>

    {#if comparison.error}
      <p class="comparison-area__error" role="alert">{i18n.text(comparison.error)}</p>
    {/if}

    {#if busy || comparison.finished}
      <div class="comparison-area__header">
        <p class="comparison-area__status" role="status">
          {i18n.t('runner.progress', {
            done: String(comparison.entries.length),
            total: String(comparison.total),
          })}
          {#if comparison.unexpected > 0}
            · {i18n.t('comparison.unexpected', { count: String(comparison.unexpected) })}
          {/if}
          {#if comparison.stopped === 'cancelled'}
            · {i18n.t('runner.stopped_cancelled')}
          {/if}
        </p>
        <label class="comparison-area__check">
          <input type="checkbox" bind:checked={comparison.onlyNotable} />
          {i18n.t('comparison.only_notable')}
        </label>
        <Button disabled={!comparison.recordable} onclick={() => void comparison.record()}>
          {i18n.t('comparison.record')}
        </Button>
      </div>
      <ComparisonTable {comparison} {environments} />
      {#if comparison.selected}
        <ComparisonDetails
          {comparison}
          entry={comparison.selected}
          role={environmentPath(environments, comparison.selected.environmentId)}
        />
      {:else}
        <p class="comparison-area__note">{i18n.t('comparison.choose_result')}</p>
      {/if}
    {:else}
      <p class="comparison-area__note">{i18n.t('comparison.intro')}</p>
    {/if}
  </form>
{/if}

<style>
  .comparison-area {
    height: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: var(--space-m);
    padding: var(--space-l);
    overflow-y: auto;
  }

  .comparison-area__header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-s) var(--space-m);
  }

  .comparison-area__title {
    flex: 1;
    min-width: 160px;
    margin: 0;
    font-size: var(--font-size-l);
    overflow-wrap: anywhere;
  }

  .comparison-area__status {
    flex: 1;
    margin: 0;
    color: var(--color-muted);
  }

  .comparison-area__roles {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-s) var(--space-l);
    margin: 0;
    padding: 0;
    border: none;
  }

  .comparison-area__legend {
    margin-bottom: var(--space-xs);
    padding: 0;
    color: var(--color-muted);
  }

  .comparison-area__form {
    display: grid;
    grid-template-columns: 2fr 1fr;
    gap: var(--space-s) var(--space-m);
  }

  .comparison-area__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-xs);
    min-width: 0;
    color: var(--color-muted);
  }

  .comparison-area__check {
    display: flex;
    align-items: center;
    gap: var(--space-s);
  }

  .comparison-area__input {
    height: var(--control-height);
    min-width: 0;
    padding: 0 var(--space-m);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-bg);
    color: var(--color-text);
  }

  .comparison-area__note {
    margin: 0;
    color: var(--color-muted);
    line-height: 1.5;
  }

  .comparison-area__error {
    margin: 0;
    color: var(--color-error);
  }
</style>
