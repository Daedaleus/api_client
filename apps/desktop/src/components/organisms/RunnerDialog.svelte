<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import MethodBadge from '../atoms/MethodBadge.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { RunEntry, RunnerState } from '../../lib/workspace/runner.svelte';

  let { runner }: { runner: RunnerState } = $props();

  let counts = $derived(runner.counts);
  let busy = $derived(runner.running !== null);

  /** A row's request: its path and, with several iterations, the iteration. */
  function name(entry: RunEntry): string {
    return entry.result.path.join(' / ');
  }

  function testsPassed(entry: RunEntry): number {
    return entry.result.tests.filter((test) => test.passed).length;
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void runner.start();
  }

  function keydown(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    runner.close();
  }
</script>

{#if runner.shown}
  <div class="runner-dialog">
    <div
      class="runner-dialog__dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="runner-dialog-title"
      tabindex="-1"
      onkeydown={keydown}
    >
      <h2 id="runner-dialog-title" class="runner-dialog__title">
        {i18n.t('runner.title', { name: runner.shown.name })}
      </h2>
      <p class="runner-dialog__note">{i18n.t('runner.intro')}</p>

      <form class="runner-dialog__form" onsubmit={submit}>
        <label class="runner-dialog__field">
          <span>{i18n.t('runner.environment')}</span>
          <select
            class="runner-dialog__input"
            disabled={busy}
            value={runner.form.environmentId ?? ''}
            onchange={(event) => (runner.form.environmentId = event.currentTarget.value || null)}
          >
            <option value="">{i18n.t('runner.no_environment')}</option>
            {#each runner.environments as environment (environment.id)}
              <option value={environment.id}>{environment.name}</option>
            {/each}
          </select>
        </label>
        <div class="runner-dialog__field">
          <span id="runner-data-file">{i18n.t('runner.data_file')}</span>
          <div class="runner-dialog__file" aria-labelledby="runner-data-file" role="group">
            <span class="runner-dialog__file-name" title={runner.form.dataFile ?? ''}>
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
        <label class="runner-dialog__field">
          <span>{i18n.t('runner.iterations')}</span>
          <input
            class="runner-dialog__input"
            inputmode="numeric"
            disabled={busy}
            bind:value={runner.form.iterations}
          />
        </label>
        <label class="runner-dialog__field">
          <span>{i18n.t('runner.delay')}</span>
          <input
            class="runner-dialog__input"
            inputmode="numeric"
            disabled={busy}
            bind:value={runner.form.delayMs}
          />
        </label>
        <label class="runner-dialog__check">
          <input type="checkbox" disabled={busy} bind:checked={runner.form.stopOnFailure} />
          {i18n.t('runner.stop_on_failure')}
        </label>
        <label class="runner-dialog__check">
          <input type="checkbox" disabled={busy} bind:checked={runner.form.allowErrorStatus} />
          {i18n.t('runner.allow_error_status')}
        </label>
        <div class="runner-dialog__actions runner-dialog__wide">
          {#if busy}
            <Button onclick={() => void runner.cancel()}>{i18n.t('runner.cancel')}</Button>
          {:else}
            <Button type="submit" variant="primary">{i18n.t('runner.start')}</Button>
          {/if}
        </div>
      </form>

      {#if runner.error}
        <p class="runner-dialog__error" role="alert">{i18n.text(runner.error)}</p>
      {/if}

      {#if busy || runner.finished}
        <p class="runner-dialog__status" role="status">
          {#if busy}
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

      {#if runner.entries.length > 0}
        <ol class="runner-dialog__results" aria-label={i18n.t('runner.results')}>
          {#each runner.entries as entry (entry.runId)}
            {@const ok = runner.passed(entry)}
            <li>
              <button
                type="button"
                class="runner-dialog__result"
                aria-label={i18n.t('runner.open', { name: name(entry) })}
                onclick={() => void runner.openEntry(entry)}
              >
                <span
                  class="runner-dialog__mark runner-dialog__mark--{ok ? 'passed' : 'failed'}"
                  title={i18n.t(ok ? 'runner.passed' : 'runner.failed')}
                >
                  {ok ? '✓' : '✗'}
                </span>
                {#if runner.iterated}
                  <span class="runner-dialog__muted">
                    {i18n.t('runner.iteration', { number: String(entry.result.iteration) })}
                  </span>
                {/if}
                <MethodBadge method={entry.result.method} />
                <span class="runner-dialog__name">{name(entry)}</span>
                {#if entry.result.outcome.kind === 'response'}
                  <span class="runner-dialog__code">{entry.result.outcome.status}</span>
                  <span class="runner-dialog__muted">{entry.result.outcome.elapsedMs} ms</span>
                {:else}
                  <span class="runner-dialog__failure">
                    {i18n.text(entry.result.outcome.error)}
                  </span>
                {/if}
                {#if entry.result.tests.length > 0}
                  <span class="runner-dialog__muted">
                    {i18n.t('runner.tests', {
                      passed: String(testsPassed(entry)),
                      total: String(entry.result.tests.length),
                    })}
                  </span>
                {/if}
              </button>
            </li>
          {/each}
        </ol>
      {/if}

      <div class="runner-dialog__actions">
        <Button variant="primary" onclick={() => runner.close()}>{i18n.t('runner.close')}</Button>
      </div>
    </div>
  </div>
{/if}

<style>
  .runner-dialog {
    position: fixed;
    inset: 0;
    z-index: 5;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.35);
  }

  .runner-dialog__dialog {
    width: min(860px, calc(100% - 2 * var(--space-l)));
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

  .runner-dialog__title {
    margin: 0;
    font-size: var(--font-size-l);
  }

  .runner-dialog__note,
  .runner-dialog__status {
    margin: 0;
    color: var(--color-muted);
    line-height: 1.5;
  }

  .runner-dialog__form {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-s) var(--space-m);
  }

  .runner-dialog__wide {
    grid-column: 1 / -1;
  }

  .runner-dialog__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-xs);
    color: var(--color-muted);
  }

  .runner-dialog__check {
    display: flex;
    align-items: center;
    gap: var(--space-s);
  }

  .runner-dialog__input {
    height: var(--control-height);
    padding: 0 var(--space-m);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-bg);
    color: var(--color-text);
  }

  .runner-dialog__file {
    display: flex;
    align-items: center;
    gap: var(--space-s);
  }

  .runner-dialog__file-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--color-text);
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
  }

  .runner-dialog__error {
    margin: 0;
    color: var(--color-error);
  }

  .runner-dialog__results {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    overflow-y: auto;
    max-height: 40vh;
  }

  .runner-dialog__result {
    width: 100%;
    display: flex;
    align-items: center;
    gap: var(--space-s);
    padding: var(--space-xs) var(--space-s);
    border: none;
    border-bottom: 1px solid var(--color-border);
    background: none;
    color: var(--color-text);
    font: inherit;
    font-size: var(--font-size-s);
    text-align: left;
    cursor: pointer;
  }

  .runner-dialog__result:hover,
  .runner-dialog__result:focus-visible {
    background: var(--color-bg);
  }

  .runner-dialog__mark {
    flex: none;
    width: 1.2em;
    font-weight: 700;
  }

  .runner-dialog__mark--passed {
    color: var(--color-success);
  }

  .runner-dialog__mark--failed {
    color: var(--color-error);
  }

  .runner-dialog__name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .runner-dialog__code {
    font-family: var(--font-mono);
  }

  .runner-dialog__muted {
    color: var(--color-muted);
    white-space: nowrap;
  }

  .runner-dialog__failure {
    color: var(--color-error);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .runner-dialog__actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-s);
  }
</style>
