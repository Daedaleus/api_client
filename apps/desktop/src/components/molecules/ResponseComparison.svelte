<script lang="ts">
  import { bodyChanges, headerChanges, type Comparable } from '../../lib/compare';
  import { folded } from '../../lib/diff';
  import { formatBytes, formatDuration } from '../../lib/format';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { ResponseView } from '../../lib/types';

  interface Props {
    /** The response shown in the viewer. */
    response: ResponseView;
    /** What it can be compared with, the most useful first. */
    others: Comparable[];
  }

  let { response, others }: Props = $props();

  let chosen = $state('');
  let other = $derived(others.find(({ id }) => id === chosen) ?? others[0]);
  let headers = $derived(other ? headerChanges(other.response.headers, response.headers) : []);
  let lines = $derived(other ? bodyChanges(other.response.body, response.body) : []);
  let changed = $derived(lines.filter(({ kind }) => kind !== 'same').length);
  let partial = $derived(
    other !== undefined && (other.response.body.truncated || response.body.truncated),
  );
  let binary = $derived(
    other !== undefined && (other.response.body.binary || response.body.binary),
  );

  const SIGNS = { same: ' ', removed: '-', added: '+' } as const;

  const summary = ({ status, reason, elapsedMs, sizeBytes }: ResponseView, timed: boolean) =>
    [
      `${status} ${reason ?? ''}`.trim(),
      ...(timed ? [formatDuration(elapsedMs)] : []),
      formatBytes(sizeBytes),
    ].join(' · ');
</script>

<div class="comparison">
  {#if other}
    <label class="comparison__choice">
      <span>{i18n.t('compare.with')}</span>
      <select
        class="comparison__select"
        value={other.id}
        onchange={(event) => (chosen = event.currentTarget.value)}
      >
        {#each others as { id, label } (id)}
          <option value={id}>{label}</option>
        {/each}
      </select>
    </label>
    <dl class="comparison__summary">
      <dt class="comparison__side comparison__side--removed">− {i18n.t('compare.before')}</dt>
      <dd>{summary(other.response, other.timed)}</dd>
      <dt class="comparison__side comparison__side--added">+ {i18n.t('compare.now')}</dt>
      <dd>{summary(response, true)}</dd>
    </dl>

    {#if headers.length > 0}
      <details class="comparison__headers">
        <summary>{i18n.t('compare.headers', { count: String(headers.length) })}</summary>
        <ul class="comparison__header-list">
          {#each headers as { name, before, after } (name)}
            <li>
              <strong>{name}</strong>
              {#if before !== null}<del class="comparison__line--removed">{before}</del>{/if}
              {#if after !== null}<ins class="comparison__line--added">{after}</ins>{/if}
            </li>
          {/each}
        </ul>
      </details>
    {/if}

    {#if binary}
      <p class="comparison__note">{i18n.t('compare.binary')}</p>
    {:else}
      {#if partial}<p class="comparison__note">{i18n.t('compare.truncated')}</p>{/if}
      {#if changed === 0}
        <p class="comparison__note" role="status">{i18n.t('compare.same')}</p>
      {:else}
        <div class="comparison__body" role="region" aria-label={i18n.t('compare.body')}>
          {#each folded(lines) as line, index (index)}
            {#if line.kind === 'gap'}
              <div class="comparison__gap">
                {i18n.t('compare.gap', { count: String(line.count) })}
              </div>
            {:else}
              <div class="comparison__line comparison__line--{line.kind}">
                {SIGNS[line.kind]}
                {line.text}
              </div>
            {/if}
          {/each}
        </div>
      {/if}
    {/if}
  {:else}
    <p class="comparison__note">{i18n.t('compare.none')}</p>
  {/if}
</div>

<style>
  .comparison {
    display: flex;
    flex-direction: column;
    gap: var(--space-m);
    padding: var(--space-m) var(--space-l);
  }

  .comparison__choice {
    display: flex;
    align-items: center;
    gap: var(--space-s);
    color: var(--color-muted);
  }

  .comparison__select {
    flex: 1;
    min-width: 0;
    height: 30px;
    padding: 0 var(--space-s);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    background: var(--color-bg);
    color: var(--color-text);
  }

  .comparison__summary {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-xs) var(--space-m);
    margin: 0;
  }

  .comparison__summary dd {
    margin: 0;
  }

  .comparison__side--removed,
  .comparison__line--removed {
    color: var(--color-error);
  }

  .comparison__side--added,
  .comparison__line--added {
    color: var(--color-success);
  }

  .comparison__headers summary {
    cursor: pointer;
  }

  .comparison__header-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-xs);
    margin: var(--space-s) 0 0;
    padding: 0;
    list-style: none;
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
    overflow-wrap: anywhere;
  }

  .comparison__header-list ins {
    text-decoration: none;
  }

  .comparison__note {
    margin: 0;
    color: var(--color-muted);
  }

  .comparison__body {
    border: 1px solid var(--color-border);
    border-radius: 6px;
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
    line-height: 1.6;
  }

  .comparison__line {
    padding: 0 var(--space-m);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .comparison__line--removed,
  .comparison__line--added {
    background: color-mix(in srgb, currentcolor 10%, transparent);
  }

  .comparison__gap {
    padding: 0 var(--space-m);
    background: var(--color-raised);
    color: var(--color-muted);
  }
</style>
