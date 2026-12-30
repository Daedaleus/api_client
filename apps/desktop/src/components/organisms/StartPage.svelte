<script lang="ts">
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import { isWebAddress, recognise } from '../../lib/quick-start';
  import type { ImportFormat } from '../../lib/workspace/import-source';
  import { baseName, requestIds } from '../../lib/workspace/tree';
  import type { Workspace } from '../../lib/workspace/workspace.svelte';
  import Button from '../atoms/Button.svelte';
  import IconButton from '../atoms/IconButton.svelte';

  let { workspace }: { workspace: Workspace } = $props();

  /** Tools whose exports can be imported from a file or folder. */
  const FORMATS: readonly ImportFormat[] = [
    'openapi',
    'postman',
    'insomnia',
    'bruno',
    'wsdl',
    'har',
  ];

  let input = $state('');
  let busy = $state(false);

  let found = $derived(recognise(input));
  let address = $derived(input.trim());

  let open = $derived(workspace.collections.collections);
  let projects = $derived(workspace.projects.known);
  let closed = $derived(
    workspace.collections.recent.filter(({ root }) => !open.some((other) => other.root === root)),
  );

  async function start(importing = found?.kind === 'description') {
    if (!found || busy) return;
    busy = true;
    try {
      if (importing) await workspace.importUrl(address);
      else if (found.kind === 'curl') await workspace.curl.paste(found.text);
      else if (found.kind === 'request') workspace.tabs.openRequest(found.method, found.url);
      else workspace.tabs.openRequest('GET', found.url);
    } finally {
      busy = false;
    }
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void start();
  }

  function keydown(event: KeyboardEvent) {
    // Shift+Enter is a new line (cURL commands often have several).
    if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
    event.preventDefault();
    void start();
  }
</script>

<section class="start-page" aria-labelledby="start-page-title">
  <div class="start-page__content">
    <h1 class="start-page__title" id="start-page-title">{i18n.t('start.title')}</h1>
    <p class="start-page__intro" id="start-page-intro">{i18n.t('start.intro')}</p>

    <form class="start-page__form" onsubmit={submit}>
      <textarea
        class="start-page__input"
        rows={Math.min(Math.max(input.split('\n').length, 1), 8)}
        spellcheck="false"
        autocomplete="off"
        aria-label={i18n.t('start.input')}
        aria-describedby="start-page-intro"
        placeholder={i18n.t('start.placeholder')}
        bind:value={input}
        onkeydown={keydown}></textarea>
      <Button type="submit" variant="primary" disabled={!found || busy}>
        {i18n.t(found?.kind === 'description' ? 'start.import' : 'start.create')}
      </Button>
    </form>
    <div class="start-page__found" role="status">
      {#if found}
        <span>{i18n.t(`start.found_${found.kind}`)}</span>
        <!-- The guess may be wrong: the other way stays one click away. -->
        {#if found.kind === 'description'}
          <button type="button" class="start-page__link" onclick={() => void start(false)}>
            {i18n.t('start.as_request')}
          </button>
        {:else if isWebAddress(address)}
          <button type="button" class="start-page__link" onclick={() => void start(true)}>
            {i18n.t('start.as_description')}
          </button>
        {/if}
      {/if}
    </div>
    {#if workspace.curl.pasteError}
      <p class="start-page__error" role="alert">{i18n.text(workspace.curl.pasteError)}</p>
    {/if}

    <div class="start-page__columns">
      <section aria-labelledby="start-page-recent">
        <h2 class="start-page__heading" id="start-page-recent">{i18n.t('start.recent')}</h2>
        {#if open.length + closed.length + projects.length === 0}
          <p class="start-page__note">{i18n.t('start.no_recent')}</p>
        {/if}
        <ul class="start-page__recent">
          {#each projects as { root, name } (root)}
            <li class="start-page__collection">
              <button
                type="button"
                class="start-page__open"
                onclick={() => void workspace.chooseProject(root)}
              >
                <span class="start-page__name">{name}</span>
                <span class="start-page__detail" title={root}>{root}</span>
              </button>
              <span class="start-page__badge">{i18n.t('project.badge')}</span>
            </li>
          {/each}
          {#each open as collection (collection.id)}
            <li class="start-page__collection">
              <div class="start-page__row">
                <span class="start-page__name">{collection.name}</span>
                <span class="start-page__detail">
                  {i18n.t('start.requests', { count: String(requestIds(collection).size) })}
                </span>
              </div>
              <span
                class="start-page__badge"
                class:start-page__badge--unsaved={collection.temporary}
              >
                {i18n.t(collection.temporary ? 'start.unsaved' : 'start.open')}
              </span>
            </li>
          {/each}
          {#each closed as { root, name } (root)}
            <li class="start-page__collection">
              <button
                type="button"
                class="start-page__open"
                onclick={() => void workspace.openFolder(root)}
              >
                <span class="start-page__name">{name || baseName(root)}</span>
                <span class="start-page__detail" title={root}>{root}</span>
              </button>
              <IconButton
                icon="close"
                label={i18n.t('start.forget', { name: name || baseName(root) })}
                onclick={() => workspace.collections.forget(root)}
              />
            </li>
          {/each}
        </ul>
        <div class="start-page__actions">
          <Button onclick={() => void workspace.openCollection()}>
            {i18n.t('start.open_folder')}
          </Button>
          <Button onclick={() => void workspace.createCollection()}>
            {i18n.t('menu.new_collection')}
          </Button>
          <Button onclick={() => void workspace.createProject()}>{i18n.t('project.new')}</Button>
        </div>
      </section>

      <section aria-labelledby="start-page-import">
        <h2 class="start-page__heading" id="start-page-import">{i18n.t('menu.import')}</h2>
        <div class="start-page__formats">
          {#each FORMATS as format (format)}
            <button
              type="button"
              class="start-page__format"
              data-format={format}
              onclick={() => void workspace.importCollection(format)}
            >
              <span class="start-page__name">{i18n.t(`start.${format}`)}</span>
              <span class="start-page__detail">{i18n.t(`start.${format}_detail`)}</span>
            </button>
          {/each}
        </div>
        <p class="start-page__note">{i18n.t('start.import_note')}</p>
      </section>
    </div>
    <p class="start-page__note">{i18n.t('start.local')}</p>
  </div>
</section>

<style>
  .start-page {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    container-type: inline-size;
  }

  .start-page__content {
    max-width: 1060px;
    margin: 0 auto;
    padding: calc(var(--space-l) * 3) var(--space-l) var(--space-l);
  }

  .start-page__title {
    margin: 0 0 var(--space-s);
    font-size: 32px;
    line-height: 1.2;
  }

  .start-page__intro {
    margin: 0 0 var(--space-l);
    color: var(--color-muted);
  }

  .start-page__form {
    display: flex;
    align-items: flex-start;
    gap: var(--space-s);
  }

  .start-page__input {
    flex: 1;
    min-width: 0;
    min-height: var(--control-height);
    padding: 7px var(--space-m);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-surface);
    color: var(--color-text);
    font-family: var(--font-mono);
    font-size: var(--font-size-m);
    line-height: 1.5;
    resize: none;
  }

  /* Keeps its height, so nothing moves while typing. */
  .start-page__found {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: var(--space-m);
    min-height: 22px;
    margin-top: var(--space-s);
    color: var(--color-muted);
    font-size: var(--font-size-s);
  }

  .start-page__link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--color-link);
    font-size: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  .start-page__error {
    margin: var(--space-s) 0 0;
    padding: var(--space-s) var(--space-m);
    border-radius: var(--radius);
    background: var(--color-error-bg);
    color: var(--color-error);
  }

  .start-page__columns {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: calc(var(--space-l) * 2);
    margin: calc(var(--space-l) * 2) 0;
  }

  @container (max-width: 720px) {
    .start-page__columns {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  .start-page__heading {
    margin: 0 0 var(--space-m);
    font-size: var(--font-size-l);
  }

  .start-page__recent {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .start-page__collection {
    display: flex;
    align-items: center;
    gap: var(--space-s);
    border-bottom: 1px solid var(--color-border);
  }

  .start-page__open,
  .start-page__format {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    border: 0;
    background: none;
    color: var(--color-text);
    text-align: left;
    cursor: pointer;
  }

  .start-page__row {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .start-page__open,
  .start-page__row {
    flex: 1;
    padding: var(--space-s) 0;
  }

  .start-page__name {
    font-weight: 600;
  }

  .start-page__open:hover .start-page__name {
    text-decoration: underline;
  }

  .start-page__detail {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--color-muted);
    font-size: var(--font-size-s);
  }

  .start-page__badge {
    padding: 1px var(--space-s);
    border-radius: 5px;
    background: var(--color-raised);
    color: var(--color-muted);
    font-size: var(--font-size-s);
    white-space: nowrap;
  }

  .start-page__badge--unsaved {
    color: var(--color-warning);
  }

  .start-page__actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-s);
    margin-top: var(--space-m);
  }

  .start-page__formats {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-s);
  }

  .start-page__format {
    padding: var(--space-m);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
  }

  .start-page__format:hover {
    background: var(--color-raised);
  }

  .start-page__note {
    margin: var(--space-m) 0 0;
    color: var(--color-muted);
    font-size: var(--font-size-s);
  }
</style>
