<script lang="ts">
  // Runs of a collection or folder: settings on top, the results as a table
  // of requests and iterations, the chosen result below.
  import Button from '../atoms/Button.svelte';
  import CollectionPicker from '../molecules/CollectionPicker.svelte';
  import RunDetails from '../molecules/RunDetails.svelte';
  import RunModes from '../molecules/RunModes.svelte';
  import RunTable from '../molecules/RunTable.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { Workspace } from '../../lib/workspace/workspace.svelte';

  let { workspace }: { workspace: Workspace } = $props();

  let runner = $derived(workspace.runner);

  let counts = $derived(runner.counts);
  let busy = $derived(runner.running !== null);

  /** Width of a part of the progress bar. */
  function share(count: number): string {
    return `${(count / Math.max(runner.total, 1)) * 100}%`;
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void runner.start();
  }
</script>

{#if runner.shown}
  <form class="run-area" onsubmit={submit}>
    <header class="run-area__header">
      <h2 class="run-area__title">{i18n.t('runner.title', { name: runner.shown.name })}</h2>
      <RunModes
        comparing={false}
        onchoose={(comparing) => void workspace.chooseRunMode(comparing)}
      />
      <CollectionPicker
        collections={workspace.navigation.available}
        chosen={runner.shown.collectionId}
        onchoose={(id) => void workspace.chooseCollection(id)}
      />
      {#if busy}
        <Button onclick={() => void runner.cancel()}>{i18n.t('runner.cancel')}</Button>
      {:else}
        <Button type="submit" variant="primary">{i18n.t('runner.start')}</Button>
      {/if}
    </header>
    <div class="run-area__form">
      <div class="run-area__field">
        <span id="runner-data-file">{i18n.t('runner.data_file')}</span>
        <div class="run-area__file" aria-labelledby="runner-data-file" role="group">
          <span class="run-area__file-name" title={runner.form.dataFile ?? ''}>
            {runner.form.dataFile ?? i18n.t('runner.no_data_file')}
          </span>
          <Button disabled={busy} onclick={() => void runner.pickDataFile()}>
            {i18n.t('runner.choose_data_file')}
          </Button>
          {#if runner.form.dataFile}
            <Button disabled={busy} onclick={() => runner.clearDataFile()}>
              {i18n.t('runner.remove_data_file')}
            </Button>
          {/if}
        </div>
      </div>
      <label class="run-area__field">
        <span>{i18n.t('runner.iterations')}</span>
        <input
          class="run-area__input"
          inputmode="numeric"
          disabled={busy}
          bind:value={runner.form.iterations}
        />
      </label>
      <label class="run-area__field">
        <span>{i18n.t('runner.delay')}</span>
        <input
          class="run-area__input"
          inputmode="numeric"
          disabled={busy}
          bind:value={runner.form.delayMs}
        />
      </label>
      <label class="run-area__check">
        <input type="checkbox" disabled={busy} bind:checked={runner.form.stopOnFailure} />
        {i18n.t('runner.stop_on_failure')}
      </label>
      <label class="run-area__check">
        <input type="checkbox" disabled={busy} bind:checked={runner.form.allowErrorStatus} />
        {i18n.t('runner.allow_error_status')}
      </label>
      <label class="run-area__check">
        <input type="checkbox" disabled={busy} bind:checked={runner.form.checkSchema} />
        {i18n.t('runner.check_schema')}
      </label>
    </div>

    {#if runner.error}
      <p class="run-area__error" role="alert">{i18n.text(runner.error)}</p>
    {/if}

    {#if busy || runner.finished}
      <p class="run-area__status" role="status">
        {#if busy && runner.repeating === null}
          {i18n.t('runner.progress', {
            done: String(runner.entries.length),
            total: String(runner.total),
          })} ·
        {/if}
        {i18n.t('runner.summary', {
          passed: String(counts.passed),
          failed: String(counts.failed),
        })}
        {#if runner.stopped === 'failure'}
          · {i18n.t('runner.stopped_failure')}
        {:else if runner.stopped === 'cancelled'}
          · {i18n.t('runner.stopped_cancelled')}
        {/if}
      </p>
    {/if}

    {#if busy || runner.finished}
      <div class="run-area__bar" aria-hidden="true">
        <span class="run-area__part run-area__part--passed" style:width={share(counts.passed)}
        ></span>
        <span class="run-area__part run-area__part--failed" style:width={share(counts.failed)}
        ></span>
      </div>
    {/if}
    {#if runner.entries.length > 0}
      <RunTable {runner} />
      {#if runner.selected}
        <RunDetails {runner} entry={runner.selected} />
      {:else}
        <p class="run-area__note">{i18n.t('runner.choose_result')}</p>
      {/if}
    {:else if !busy}
      <p class="run-area__note">{i18n.t('runner.intro')}</p>
    {/if}
  </form>
{/if}

<style>
  .run-area {
    height: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: var(--space-m);
    padding: var(--space-l);
    overflow-y: auto;
  }

  .run-area__header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-s);
  }

  .run-area__title {
    flex: 1;
    min-width: 160px;
    margin: 0;
    font-size: var(--font-size-l);
    overflow-wrap: anywhere;
  }

  .run-area__note,
  .run-area__status {
    margin: 0;
    color: var(--color-muted);
    line-height: 1.5;
  }

  .run-area__bar {
    flex: none;
    display: flex;
    height: 6px;
    border-radius: 3px;
    background: var(--color-raised);
    overflow: hidden;
  }

  .run-area__part--passed {
    background: var(--color-success);
  }

  .run-area__part--failed {
    background: var(--color-error);
  }

  .run-area__form {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-s) var(--space-m);
  }

  .run-area__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-xs);
    color: var(--color-muted);
  }

  .run-area__check {
    display: flex;
    align-items: center;
    gap: var(--space-s);
  }

  .run-area__input {
    height: var(--control-height);
    padding: 0 var(--space-m);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-bg);
    color: var(--color-text);
  }

  .run-area__file {
    display: flex;
    align-items: center;
    gap: var(--space-s);
  }

  .run-area__file-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--color-text);
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
  }

  .run-area__error {
    margin: 0;
    color: var(--color-error);
  }
</style>
