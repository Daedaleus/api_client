<script lang="ts">
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { FlowRequestResult, FlowResult } from '../../lib/types';
  import FlowTimeline from './FlowTimeline.svelte';

  interface Props {
    results: FlowResult[];
    /** Opens a request with its response. */
    onopen: (request: FlowRequestResult) => void;
  }

  let { results, onopen }: Props = $props();
</script>

{#snippet mark(ok: boolean)}
  <span
    class="flow-results__mark flow-results__mark--{ok ? 'passed' : 'failed'}"
    title={i18n.t(ok ? 'runner.passed' : 'runner.failed')}
  >
    {ok ? '✓' : '✗'}
  </span>
{/snippet}

{#if results.length > 0}
  <ol class="flow-results" aria-label={i18n.t('runner.results')}>
    {#each results as flow (flow.name)}
      <li class="flow-results__flow">
        <strong>{flow.name}</strong>
        {#if flow.error}
          <p class="flow-results__failure">{i18n.text(flow.error)}</p>
        {/if}
        {#each flow.tests as test, index (index)}
          <!-- What a test did is shown at once only where it failed. -->
          <details class="flow-results__test" open={test.failure !== null}>
            <summary>
              {@render mark(test.failure === null)}
              {test.name}
              <span class="flow-results__muted">{test.elapsedMs} ms</span>
              {#if test.retried.length > 0}
                <span class="flow-results__retried">
                  {i18n.t('flows.retried', { count: String(test.retried.length) })}
                </span>
              {/if}
            </summary>
            {#each test.retried as failure, attempt (attempt)}
              <p class="flow-results__muted">{failure}</p>
            {/each}
            {#if test.failure !== null}
              <p class="flow-results__failure">{test.failure}</p>
            {/if}
            <FlowTimeline {test} {onopen} />
          </details>
        {/each}
      </li>
    {/each}
  </ol>
{/if}

<style>
  .flow-results {
    margin: 0;
    padding: var(--space-s) var(--space-m);
    list-style: none;
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    font-size: var(--font-size-s);
  }

  .flow-results__flow + .flow-results__flow {
    margin-top: var(--space-m);
  }

  .flow-results__test {
    margin-top: var(--space-xs);
  }

  .flow-results__mark {
    font-weight: 700;
  }

  .flow-results__mark--passed {
    color: var(--color-success);
  }

  .flow-results__mark--failed,
  .flow-results__failure {
    color: var(--color-error);
  }

  .flow-results__failure {
    margin: var(--space-xs) 0;
    overflow-wrap: anywhere;
  }

  .flow-results__retried {
    color: var(--color-warning);
  }

  .flow-results__muted {
    color: var(--color-muted);
  }
</style>
