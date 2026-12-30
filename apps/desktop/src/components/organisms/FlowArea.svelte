<script lang="ts">
  // The flows of a collection: list, editor and the last run side by side.
  // The tree of requests stays visible next to them.
  import { tick } from 'svelte';

  import Button from '../atoms/Button.svelte';
  import CollectionPicker from '../molecules/CollectionPicker.svelte';
  import FlowResults from '../molecules/FlowResults.svelte';
  import ScriptEditor from '../molecules/ScriptEditor.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { Workspace } from '../../lib/workspace/workspace.svelte';

  let { workspace }: { workspace: Workspace } = $props();

  let flows = $derived(workspace.flows);
  /** Checker and completion with the API of flows. */
  let assist = $derived(workspace.flowAssist);

  let editor = $state<ScriptEditor>();
  let busy = $derived(flows.running !== null);
  let tests = $derived(flows.results.flatMap((flow) => flow.tests));
  let passedTests = $derived(tests.filter((test) => test.failure === null).length);
  let passed = $derived(
    passedTests === tests.length && flows.results.every((flow) => flow.error === null),
  );

  // The tree adds requests to the editor on screen.
  $effect(() => {
    flows.editor = editor;
    return () => (flows.editor = undefined);
  });

  /** Shows a line of a flow, e.g. the one that failed. */
  async function goToLine(flow: string, line: number) {
    await flows.select(flow);
    if (flows.selected !== flow) return;
    await tick();
    editor?.goToLine(line);
  }
</script>

<section class="flow-area" aria-label={i18n.t('flows.list')}>
  <nav class="flow-area__list" aria-label={i18n.t('flows.list')}>
    {#each flows.names as name (name)}
      <button
        type="button"
        class="flow-area__flow"
        class:flow-area__flow--active={name === flows.selected}
        aria-current={name === flows.selected}
        onclick={() => void flows.select(name)}
      >
        {name}{name === flows.selected && flows.dirty ? ' •' : ''}
      </button>
    {:else}
      <p class="flow-area__note">{i18n.t('flows.none')}</p>
    {/each}
    <Button onclick={() => void flows.create()}>{i18n.t('flows.new')}</Button>
  </nav>

  <header class="flow-area__header">
    <h2 class="flow-area__title">{flows.selected ?? flows.collection?.name ?? ''}</h2>
    {#if flows.shown !== null}
      <CollectionPicker
        collections={workspace.navigation.available}
        chosen={flows.shown}
        onchoose={(id) => void workspace.chooseCollection(id)}
      />
    {/if}
    {#if flows.selected !== null}
      <Button onclick={() => void flows.remove()}>{i18n.t('flows.delete')}</Button>
      <Button disabled={!flows.dirty} onclick={() => void flows.save()}>
        {i18n.t('flows.save')}
      </Button>
    {/if}
    {#if busy}
      <Button onclick={() => void flows.cancel()}>{i18n.t('runner.cancel')}</Button>
    {:else}
      <Button disabled={flows.names.length === 0} onclick={() => void flows.run('all')}>
        {i18n.t('flows.run_all')}
      </Button>
      <Button
        variant="primary"
        disabled={flows.selected === null}
        onclick={() => void flows.run('selected')}
      >
        {i18n.t('flows.run')}
      </Button>
    {/if}
  </header>

  {#if flows.error}
    <p class="flow-area__error" role="alert">{i18n.text(flows.error)}</p>
  {/if}

  <div class="flow-area__body">
    <div class="flow-area__editor">
      {#if flows.selected === null}
        <p class="flow-area__note">{i18n.t('flows.intro')}</p>
      {:else}
        {#key flows.selected}
          <ScriptEditor
            bind:this={editor}
            bind:value={flows.source}
            label={i18n.t('flows.source')}
            fill
            {assist}
          />
        {/key}
      {/if}
    </div>
    <aside class="flow-area__run" aria-label={i18n.t('flows.last_run')}>
      <h3 class="flow-area__subtitle">
        {i18n.t('flows.last_run')}
        {#if tests.length > 0}
          <span class="flow-area__count" class:flow-area__count--failed={!passed}>
            {i18n.t('flows.count', {
              passed: String(passedTests),
              total: String(tests.length),
            })}
          </span>
        {/if}
      </h3>
      {#if busy || flows.results.length > 0 || flows.cancelled}
        <p class="flow-area__note" role="status">
          {#if busy}
            {i18n.t('runner.progress', {
              done: String(flows.results.length),
              total: String(flows.total),
            })}
          {:else if flows.cancelled}
            {i18n.t('runner.stopped_cancelled')}
          {:else}
            {i18n.t(passed ? 'flows.all_passed' : 'flows.some_failed')}
          {/if}
        </p>
      {:else}
        <p class="flow-area__note">{i18n.t('flows.no_run')}</p>
      {/if}
      <FlowResults
        results={flows.results}
        onopen={(request) => void flows.openRequest(request.runId)}
        online={(flow, line) => void goToLine(flow, line)}
      />
    </aside>
  </div>
</section>

<style>
  .flow-area {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .flow-area__list {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-xs);
    max-height: 96px;
    padding: var(--space-s) var(--space-l);
    overflow-y: auto;
    background: var(--color-surface);
    border-bottom: 1px solid var(--color-border);
  }

  .flow-area__flow {
    padding: var(--space-xs) var(--space-m);
    border: none;
    border-radius: 6px;
    background: none;
    color: var(--color-muted);
    font: inherit;
    cursor: pointer;
  }

  .flow-area__flow:hover,
  .flow-area__flow--active {
    background: var(--color-raised);
    color: var(--color-text);
  }

  .flow-area__flow--active {
    box-shadow: inset 0 -2px 0 var(--color-accent);
  }

  .flow-area__header {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-s);
    padding: var(--space-m) var(--space-l);
    border-bottom: 1px solid var(--color-border);
  }

  .flow-area__title {
    flex: 1;
    min-width: 120px;
    margin: 0;
    font-size: var(--font-size-l);
    overflow-wrap: anywhere;
  }

  .flow-area__body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    grid-template-columns: minmax(0, 3fr) minmax(280px, 2fr);
  }

  .flow-area__editor {
    min-width: 0;
    min-height: 0;
    padding: var(--space-m);
  }

  .flow-area__run {
    min-width: 0;
    padding: var(--space-m) var(--space-l);
    overflow-y: auto;
    border-left: 1px solid var(--color-border);
  }

  .flow-area__subtitle {
    display: flex;
    align-items: center;
    gap: var(--space-s);
    margin: 0 0 var(--space-s);
    font-size: var(--font-size-m);
  }

  .flow-area__count {
    padding: 0 var(--space-s);
    border-radius: 6px;
    background: var(--color-raised);
    color: var(--color-success);
    font-size: var(--font-size-s);
  }

  .flow-area__count--failed {
    background: var(--color-error-bg);
    color: var(--color-error);
  }

  .flow-area__note {
    margin: 0;
    color: var(--color-muted);
    line-height: 1.5;
  }

  .flow-area__error {
    margin: 0;
    padding: var(--space-s) var(--space-l);
    background: var(--color-error-bg);
    color: var(--color-error);
  }

  /* Too narrow for both: the run moves below the editor. */
  @media (max-width: 1050px) {
    .flow-area__body {
      grid-template-rows: minmax(0, 1fr) minmax(0, 1fr);
      grid-template-columns: minmax(0, 1fr);
    }

    .flow-area__run {
      border-top: 1px solid var(--color-border);
      border-left: none;
    }
  }
</style>
