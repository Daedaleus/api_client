<script lang="ts">
  // An update from the source before it is written: conflicts to decide on,
  // what is taken over, what is gone, and what is never touched.
  import Button from '../atoms/Button.svelte';
  import MethodBadge from '../atoms/MethodBadge.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { UpdateNote } from '../../lib/types';
  import type { Conflict, SourceUpdate } from '../../lib/workspace/source-update.svelte';

  let { update }: { update: SourceUpdate } = $props();

  function badge(note: UpdateNote): string {
    if (note.field) return i18n.t(`update.field_${note.field}`);
    return i18n.t(note.kind === 'variableAdded' ? 'update.new_variable' : 'update.new');
  }
</script>

{#snippet head(note: UpdateNote, label: string)}
  <div class="update-area__row">
    {#if note.method}<MethodBadge method={note.method} />{/if}
    <span class="update-area__name">{note.item}</span>
    <span class="update-area__badge">{label}</span>
  </div>
{/snippet}

{#snippet version(title: string, text: string | null, chosen: boolean)}
  <div class="update-area__version" class:update-area__version--chosen={chosen}>
    <h4 class="update-area__version-title">{title}</h4>
    {#if text}
      <pre class="update-area__text">{text}</pre>
    {:else}
      <p class="update-area__note">{i18n.t('update.empty')}</p>
    {/if}
  </div>
{/snippet}

{#snippet choice(conflict: Conflict, take: boolean, label: string)}
  <label class="update-area__choice">
    <input
      type="radio"
      name={`${conflict.requestId}/${conflict.field}`}
      disabled={update.busy}
      checked={update.takes(conflict) === take}
      onchange={() => update.decide(conflict, take)}
    />
    {label}
  </label>
{/snippet}

{#if update.collection}
  <section class="update-area" aria-labelledby="update-area-title">
    <header class="update-area__header">
      <div class="update-area__heading">
        <h2 id="update-area-title" class="update-area__title">
          {i18n.t('update.preview_title', { name: update.collection.name })}
        </h2>
        <p class="update-area__source">{update.source}</p>
      </div>
      <Button disabled={update.busy} onclick={() => update.close()}>
        {i18n.t('dialog.cancel')}
      </Button>
      <Button variant="primary" disabled={update.busy} onclick={() => void update.apply()}>
        {update.count > 0
          ? i18n.t('update.apply', { count: String(update.count) })
          : i18n.t('update.apply_nothing')}
      </Button>
    </header>
    {#if update.error}
      <p class="update-area__error" role="alert">{i18n.text(update.error)}</p>
    {/if}
    <div class="update-area__body">
      <div class="update-area__changes">
        {#if update.conflicts.length > 0}
          <h3 class="update-area__subtitle">{i18n.t('update.conflicts')}</h3>
          <p class="update-area__note">{i18n.t('update.conflicts_note')}</p>
          {#each update.conflicts as conflict (`${conflict.requestId}/${conflict.field}`)}
            {@const label = badge(conflict)}
            <fieldset class="update-area__conflict">
              <legend class="update-area__legend">{conflict.item}: {label}</legend>
              {@render head(conflict, label)}
              <div class="update-area__versions">
                {@render version(i18n.t('update.mine'), conflict.mine, !update.takes(conflict))}
                {@render version(i18n.t('update.theirs'), conflict.theirs, update.takes(conflict))}
              </div>
              <div class="update-area__choices">
                {@render choice(conflict, false, i18n.t('update.keep_mine'))}
                {@render choice(conflict, true, i18n.t('update.take_theirs'))}
              </div>
            </fieldset>
          {/each}
        {/if}
        {#if update.changes.length > 0}
          <h3 class="update-area__subtitle">{i18n.t('update.changes')}</h3>
          <ul class="update-area__list">
            {#each update.changes as note, index (index)}
              <li class="update-area__item">
                {#if note.field}
                  <details>
                    <summary class="update-area__summary">
                      {@render head(note, badge(note))}
                    </summary>
                    <div class="update-area__versions">
                      {@render version(i18n.t('update.before'), note.mine, false)}
                      {@render version(i18n.t('update.after'), note.theirs, false)}
                    </div>
                  </details>
                {:else}
                  {@render head(note, badge(note))}
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
        {#if update.gone.length > 0}
          <h3 class="update-area__subtitle">{i18n.t('update.gone')}</h3>
          <p class="update-area__note">{i18n.t('update.gone_note')}</p>
          <ul class="update-area__list">
            {#each update.gone as note, index (index)}
              <li class="update-area__item">{@render head(note, i18n.t('update.stays'))}</li>
            {/each}
          </ul>
        {/if}
      </div>
      <aside class="update-area__untouched">
        <h3 class="update-area__subtitle">{i18n.t('update.untouched')}</h3>
        <ul class="update-area__untouched-list">
          <li>{i18n.t('update.untouched_auth')}</li>
          <li>{i18n.t('update.untouched_variables')}</li>
          <li>{i18n.t('update.untouched_scripts')}</li>
          <li>{i18n.t('update.untouched_environments')}</li>
          <li>{i18n.t('update.untouched_flows')}</li>
        </ul>
      </aside>
    </div>
  </section>
{/if}

<style>
  .update-area {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .update-area__header {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-s);
    padding: var(--space-m) var(--space-l);
    background: var(--color-surface);
    border-bottom: 1px solid var(--color-border);
  }

  .update-area__heading {
    flex: 1;
    min-width: 200px;
  }

  .update-area__title {
    margin: 0;
    font-size: var(--font-size-l);
    overflow-wrap: anywhere;
  }

  .update-area__source {
    margin: var(--space-xs) 0 0;
    color: var(--color-muted);
    overflow-wrap: anywhere;
  }

  .update-area__error {
    margin: 0;
    padding: var(--space-s) var(--space-l);
    background: var(--color-error-bg);
    color: var(--color-error);
  }

  .update-area__body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    grid-template-columns: minmax(0, 1fr) minmax(200px, 260px);
  }

  .update-area__changes,
  .update-area__untouched {
    min-width: 0;
    padding: var(--space-l);
    overflow-y: auto;
  }

  .update-area__untouched {
    border-left: 1px solid var(--color-border);
  }

  .update-area__subtitle {
    margin: 0 0 var(--space-s);
    font-size: var(--font-size-l);
  }

  .update-area__note {
    margin: 0 0 var(--space-m);
    color: var(--color-muted);
    line-height: 1.5;
  }

  .update-area__untouched-list {
    margin: 0;
    padding-left: var(--space-l);
    line-height: 1.8;
  }

  .update-area__conflict {
    min-width: 0;
    margin: 0 0 var(--space-xl);
    padding: 0;
    border: none;
  }

  /* The row below says the same with colours. */
  .update-area__legend {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .update-area__row {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: var(--space-m);
    padding: var(--space-s) 0;
  }

  .update-area__name {
    flex: 1;
    min-width: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .update-area__badge {
    padding: 2px var(--space-s);
    border-radius: 6px;
    background: var(--color-raised);
    color: var(--color-link);
    font-size: var(--font-size-s);
    font-weight: 600;
  }

  .update-area__versions {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: var(--space-m);
    margin-bottom: var(--space-s);
  }

  .update-area__version {
    min-width: 0;
    padding: var(--space-m);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-code-bg);
  }

  .update-area__version--chosen {
    border-color: var(--color-focus);
  }

  .update-area__version-title {
    margin: 0 0 var(--space-s);
    font-size: var(--font-size-s);
  }

  .update-area__text {
    max-height: 260px;
    margin: 0;
    overflow: auto;
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
    line-height: 1.6;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .update-area__choices {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-l);
  }

  .update-area__choice {
    display: flex;
    align-items: center;
    gap: var(--space-s);
    cursor: pointer;
  }

  .update-area__list {
    margin: 0 0 var(--space-xl);
    padding: 0;
    list-style: none;
  }

  .update-area__item {
    border-bottom: 1px solid var(--color-border);
  }

  .update-area__summary {
    display: flex;
    align-items: center;
    gap: var(--space-s);
    cursor: pointer;
  }

  .update-area__summary::before {
    content: '▸';
    color: var(--color-muted);
  }

  details[open] > .update-area__summary::before {
    content: '▾';
  }
</style>
