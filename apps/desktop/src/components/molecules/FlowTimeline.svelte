<script lang="ts">
  // What happened in a test of a flow, in order: a line per event, and a bar
  // where on the test's time axis steps and requests were.
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { FlowRequestResult, FlowTestResult, FlowTimelineEntry } from '../../lib/types';

  interface Props {
    test: FlowTestResult;
    onopen: (request: FlowRequestResult) => void;
  }

  let { test, onopen }: Props = $props();

  /** Bars shorter than this could not be seen. */
  const MIN_WIDTH = 1;

  function bar(entry: FlowTimelineEntry): string {
    const total = Math.max(test.elapsedMs, 1);
    const left = Math.min((entry.startMs / total) * 100, 100 - MIN_WIDTH);
    const width = Math.min(Math.max((entry.elapsedMs / total) * 100, MIN_WIDTH), 100 - left);
    return `left: ${left}%; width: ${width}%`;
  }

  /** Whether an event went wrong; `null` where that makes no sense. */
  function ok({ event }: FlowTimelineEntry): boolean | null {
    if (event.kind === 'step') return event.failure === null;
    if (event.kind === 'check') return event.passed;
    if (event.kind === 'request') return event.request.outcome.kind === 'response';
    return null;
  }
</script>

{#if test.timeline.length > 0}
  <ul class="flow-timeline" aria-label={i18n.t('flows.timeline')}>
    {#each test.timeline as entry, index (index)}
      {@const event = entry.event}
      <li class="flow-timeline__entry flow-timeline__entry--{event.kind}">
        <span
          class="flow-timeline__text"
          class:flow-timeline__text--failed={ok(entry) === false}
          style="padding-left: {entry.depth * 16}px"
        >
          {#if event.kind === 'request'}
            {@const { request } = event}
            {#if request.runId === null}
              {request.method} {request.path}
            {:else}
              <button
                type="button"
                class="flow-timeline__open"
                title={i18n.t('flows.open_response')}
                onclick={() => onopen(request)}
              >
                {request.method}
                {request.path}
              </button>
            {/if}
            –
            {#if request.outcome.kind === 'response'}
              {request.outcome.status}
            {:else}
              {i18n.text(request.outcome.error)}
            {/if}
          {:else if event.kind === 'step'}
            {event.failure === null ? '✓' : '✗'} {event.name}
          {:else if event.kind === 'check'}
            {event.passed ? '✓' : '✗'} {event.text}
          {:else if event.kind === 'log'}
            {event.text}
          {:else}
            {i18n.t('flows.attempt', { number: String(event.attempt) })}
          {/if}
        </span>
        {#if event.kind === 'step' || event.kind === 'request'}
          <span class="flow-timeline__time">{entry.elapsedMs} ms</span>
          <span class="flow-timeline__axis" aria-hidden="true">
            <span class="flow-timeline__bar" style={bar(entry)}></span>
          </span>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .flow-timeline {
    margin: var(--space-xs) 0 var(--space-s);
    padding: 0 0 0 var(--space-l);
    list-style: none;
  }

  .flow-timeline__entry {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 64px 160px;
    gap: var(--space-s);
    align-items: center;
    padding: 2px 0;
  }

  .flow-timeline__entry--step {
    font-weight: 500;
  }

  .flow-timeline__entry--check,
  .flow-timeline__time {
    color: var(--color-muted);
  }

  .flow-timeline__entry--log {
    font-family: var(--font-mono);
    white-space: pre-wrap;
  }

  .flow-timeline__entry--retry {
    color: var(--color-warning);
  }

  .flow-timeline__text {
    overflow-wrap: anywhere;
  }

  .flow-timeline__text--failed {
    color: var(--color-error);
  }

  .flow-timeline__time {
    font-weight: 400;
    text-align: right;
  }

  .flow-timeline__open {
    padding: 0;
    border: none;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    text-decoration: underline;
    cursor: pointer;
  }

  .flow-timeline__axis {
    position: relative;
    height: 8px;
    border-radius: 4px;
    background: var(--color-raised);
  }

  .flow-timeline__bar {
    position: absolute;
    top: 0;
    bottom: 0;
    border-radius: 4px;
    background: var(--color-accent);
  }
</style>
