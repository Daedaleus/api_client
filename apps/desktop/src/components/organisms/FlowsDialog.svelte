<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import FlowResults from '../molecules/FlowResults.svelte';
  import ScriptEditor from '../molecules/ScriptEditor.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { ScriptAssist } from '../../lib/script-assist';
  import type { FlowsState } from '../../lib/workspace/flows.svelte';

  interface Props {
    flows: FlowsState;
    /** Checker and completion with the API of flows. */
    assist?: ScriptAssist | undefined;
  }

  let { flows, assist }: Props = $props();

  let busy = $derived(flows.running !== null);
  let passed = $derived(
    flows.results
      .flatMap((flow) => [...flow.tests.map((test) => test.failure === null), !flow.error])
      .every(Boolean),
  );

  function keydown(event: KeyboardEvent) {
    const saves = (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's';
    if (!saves && event.key !== 'Escape') return;
    // Escape in the editor closes its suggestions first.
    if (!saves && event.defaultPrevented) return;
    event.preventDefault();
    // The page would save the request behind the dialog.
    event.stopPropagation();
    if (saves) void flows.save();
    else void flows.close();
  }
</script>

{#if flows.shown}
  <div class="flows-dialog">
    <div
      class="flows-dialog__dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="flows-dialog-title"
      tabindex="-1"
      onkeydown={keydown}
    >
      <h2 id="flows-dialog-title" class="flows-dialog__title">
        {i18n.t('flows.title', { name: flows.shown.name })}
      </h2>
      <p class="flows-dialog__note">{i18n.t('flows.intro')}</p>

      <div class="flows-dialog__body">
        <nav class="flows-dialog__list" aria-label={i18n.t('flows.list')}>
          {#each flows.names as name (name)}
            <button
              type="button"
              class="flows-dialog__flow"
              class:flows-dialog__flow--active={name === flows.selected}
              aria-current={name === flows.selected}
              onclick={() => void flows.select(name)}
            >
              {name}{name === flows.selected && flows.dirty ? ' •' : ''}
            </button>
          {:else}
            <p class="flows-dialog__note">{i18n.t('flows.none')}</p>
          {/each}
          <Button onclick={() => void flows.create()}>{i18n.t('flows.new')}</Button>
        </nav>
        <div class="flows-dialog__editor">
          {#if flows.selected !== null}
            {#key flows.selected}
              <ScriptEditor bind:value={flows.source} label={i18n.t('flows.source')} {assist} />
            {/key}
            <div class="flows-dialog__actions">
              <Button onclick={() => void flows.remove()}>{i18n.t('flows.delete')}</Button>
              <Button disabled={!flows.dirty} onclick={() => void flows.save()}>
                {i18n.t('flows.save')}
              </Button>
            </div>
          {/if}
        </div>
      </div>

      <div class="flows-dialog__run">
        <label class="flows-dialog__environment">
          <span>{i18n.t('runner.environment')}</span>
          <select
            class="flows-dialog__select"
            disabled={busy}
            value={flows.environmentId ?? ''}
            onchange={(event) => (flows.environmentId = event.currentTarget.value || null)}
          >
            <option value="">{i18n.t('runner.no_environment')}</option>
            {#each flows.environments as environment (environment.id)}
              <option value={environment.id}>{environment.name}</option>
            {/each}
          </select>
        </label>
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
      </div>

      {#if flows.error}
        <p class="flows-dialog__error" role="alert">{i18n.text(flows.error)}</p>
      {/if}
      {#if busy || flows.results.length > 0 || flows.cancelled}
        <p class="flows-dialog__note" role="status">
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
      {/if}
      <FlowResults
        results={flows.results}
        onopen={(request) => void flows.openRequest(request.runId)}
      />

      <div class="flows-dialog__actions">
        <Button onclick={() => void flows.close()}>{i18n.t('runner.close')}</Button>
      </div>
    </div>
  </div>
{/if}

<style>
  .flows-dialog {
    position: fixed;
    inset: 0;
    z-index: 5;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.35);
  }

  .flows-dialog__dialog {
    width: min(1080px, calc(100% - 2 * var(--space-l)));
    max-height: calc(100% - 2 * var(--space-l));
    display: flex;
    flex-direction: column;
    gap: var(--space-m);
    padding: var(--space-xl);
    border-radius: var(--radius);
    background: var(--color-surface);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.35);
    overflow-y: auto;
  }

  .flows-dialog__title {
    margin: 0;
    font-size: var(--font-size-l);
  }

  .flows-dialog__note {
    margin: 0;
    color: var(--color-muted);
    line-height: 1.5;
  }

  .flows-dialog__body {
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr);
    gap: var(--space-m);
  }

  .flows-dialog__list {
    display: flex;
    flex-direction: column;
    gap: var(--space-xs);
  }

  .flows-dialog__flow {
    padding: var(--space-xs) var(--space-s);
    border: none;
    border-radius: 6px;
    background: none;
    color: var(--color-text);
    font: inherit;
    text-align: left;
    overflow-wrap: anywhere;
    cursor: pointer;
  }

  .flows-dialog__flow:hover,
  .flows-dialog__flow--active {
    background: var(--color-raised);
  }

  .flows-dialog__flow--active {
    font-weight: 500;
  }

  .flows-dialog__editor {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
  }

  .flows-dialog__run,
  .flows-dialog__actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-s);
  }

  .flows-dialog__environment {
    flex: 1;
    display: flex;
    align-items: center;
    gap: var(--space-s);
    color: var(--color-muted);
  }

  .flows-dialog__select {
    height: var(--control-height);
    padding: 0 var(--space-m);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-bg);
    color: var(--color-text);
  }

  .flows-dialog__error {
    margin: 0;
    color: var(--color-error);
  }
</style>
