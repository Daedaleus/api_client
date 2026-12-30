<script lang="ts">
  // What happened in a test of a flow, as a line of stations: steps and
  // requests, each with its requests, checks and logs below.
  import { stations, succeeded } from '../../lib/flow-stations';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { FlowRequestResult, FlowTestResult, FlowTimelineEntry } from '../../lib/types';

  interface Props {
    test: FlowTestResult;
    onopen: (request: FlowRequestResult) => void;
  }

  let { test, onopen }: Props = $props();

  let line = $derived(stations(test.timeline));
</script>

{#snippet content({ event }: FlowTimelineEntry)}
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
{/snippet}

{#if line.length > 0}
  <ol class="flow-timeline" aria-label={i18n.t('flows.timeline')}>
    {#each line as station, index (index)}
      <li
        class="flow-timeline__station"
        class:flow-timeline__station--failed={!station.passed}
        class:flow-timeline__station--plain={station.entry === null}
      >
        {#if station.entry}
          <div class="flow-timeline__title">
            <span class="flow-timeline__text">{@render content(station.entry)}</span>
            <span class="flow-timeline__time">{station.entry.elapsedMs} ms</span>
          </div>
        {/if}
        {#each station.details as entry, detail (detail)}
          {@const { kind } = entry.event}
          <div
            class="flow-timeline__detail flow-timeline__detail--{kind}"
            class:flow-timeline__detail--failed={succeeded(entry) === false}
            style:padding-left="{Math.max(entry.depth - 1, 0) * 12}px"
          >
            <span class="flow-timeline__text">{@render content(entry)}</span>
            {#if kind === 'step' || kind === 'request'}
              <span class="flow-timeline__time">{entry.elapsedMs} ms</span>
            {/if}
          </div>
        {/each}
      </li>
    {/each}
  </ol>
{/if}

<style>
  .flow-timeline {
    margin: var(--space-s) 0;
    padding: 0;
    list-style: none;
  }

  .flow-timeline__station {
    position: relative;
    padding: 0 0 var(--space-m) 28px;
    line-height: 1.6;
  }

  /* The line to the next station. */
  .flow-timeline__station:not(:last-child)::before {
    content: '';
    position: absolute;
    top: 10px;
    bottom: -10px;
    left: 7px;
    width: 2px;
    background: var(--color-border);
  }

  .flow-timeline__station::after {
    content: '';
    position: absolute;
    top: 3px;
    left: 1px;
    width: 14px;
    height: 14px;
    box-sizing: border-box;
    border: 3px solid var(--color-success);
    border-radius: 50%;
    background: var(--color-bg);
  }

  .flow-timeline__station--failed::after {
    border-color: var(--color-error);
    background: var(--color-error);
  }

  .flow-timeline__station--plain::after {
    top: 7px;
    left: 4px;
    width: 8px;
    height: 8px;
    border-color: var(--color-muted);
  }

  .flow-timeline__title,
  .flow-timeline__detail {
    display: flex;
    gap: var(--space-s);
  }

  .flow-timeline__title {
    font-weight: 600;
  }

  .flow-timeline__detail--check {
    color: var(--color-muted);
  }

  .flow-timeline__detail--log {
    font-family: var(--font-mono);
    white-space: pre-wrap;
  }

  .flow-timeline__detail--retry {
    color: var(--color-warning);
  }

  .flow-timeline__detail--failed {
    color: var(--color-error);
  }

  .flow-timeline__text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .flow-timeline__time {
    flex: none;
    font-weight: 400;
    color: var(--color-muted);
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
</style>
