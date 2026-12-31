<script lang="ts">
  // All environments of a collection on one page: the table of values, what
  // is missing, who can read the secrets and which value wins.
  import Button from '../atoms/Button.svelte';
  import BuiltInValues from '../molecules/BuiltInValues.svelte';
  import CollectionPicker from '../molecules/CollectionPicker.svelte';
  import Icon from '../atoms/Icon.svelte';
  import LinkButton from '../atoms/LinkButton.svelte';
  import VariableTable from '../molecules/VariableTable.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { Step } from '../../lib/workspace/environment-table.svelte';
  import { requestPath } from '../../lib/workspace/tree';
  import type { Workspace } from '../../lib/workspace/workspace.svelte';

  let { workspace }: { workspace: Workspace } = $props();

  let table = $derived(workspace.environmentTable);
  let collection = $derived(table.collection);
  let environment = $derived(workspace.environments.of(collection));
  let environments = $derived(workspace.environments.layers(collection));
  /** The request in front, if it is one of this collection. */
  let tab = $derived.by(() => {
    const { active } = workspace.tabs;
    return active?.saved?.collectionId === collection?.id ? active : null;
  });
  let explained = $derived(table.explained ?? table.names[0] ?? null);
  let steps = $derived(explained === null ? [] : table.origin(explained, environments, tab));
  let winner = $derived(steps.filter((step) => step.value !== null).at(-1));

  // Changed here, in an editor or by git: what is missing changes with it.
  $effect(() => {
    if (collection) void table.load();
  });

  function place(step: Step): string {
    switch (step.kind) {
      case 'collection':
        return i18n.t('variables.collection');
      case 'request':
        return i18n.t('variables.request');
      default:
        return step.name;
    }
  }

  async function addVariable() {
    const name = await workspace.dialogs.askName({ key: 'variables.new', args: {} });
    if (name) table.add(name);
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void table.save();
  }
</script>

{#if collection}
  {@const { id } = collection}
  <form class="environment-area" onsubmit={submit}>
    <header class="environment-area__header">
      <div class="environment-area__heading">
        <h2 class="environment-area__title">
          {i18n.t('variables.heading', { name: collection.name })}
        </h2>
        <p class="environment-area__note">{i18n.t('variables.intro')}</p>
      </div>
      <CollectionPicker
        collections={workspace.navigation.available}
        chosen={id}
        onchoose={(other) => void workspace.chooseCollection(other)}
      />
      <Button onclick={() => void workspace.newEnvironment(id)}>{i18n.t('env.new')}</Button>
      <Button onclick={() => void addVariable()}>{i18n.t('variables.new')}</Button>
      {#if table.dirty}
        <Button onclick={() => table.discard()}>{i18n.t('variables.discard')}</Button>
      {/if}
      <Button type="submit" variant="primary" disabled={!table.dirty || table.saving}>
        {table.saving ? i18n.t('editor.saving') : i18n.t('editor.save')}
      </Button>
    </header>

    {#if table.error}
      <p class="environment-area__error" role="alert">{i18n.text(table.error)}</p>
    {/if}

    {#if table.missing.length > 0}
      <ul class="environment-area__missing" aria-label={i18n.t('variables.missing_values')}>
        {#each table.missing as { name, where, requestIds } (name)}
          <li>
            <details>
              <summary>
                <code>{name}</code>
                {i18n.t(where[0] === '' ? 'variables.missing_nowhere' : 'variables.missing_in', {
                  where: where.join(', '),
                  count: String(requestIds.length),
                })}
              </summary>
              <ul class="environment-area__requests">
                {#each requestIds as requestId (requestId)}
                  <li>
                    <button
                      type="button"
                      class="environment-area__link"
                      onclick={() => void workspace.openRequest(id, requestId)}
                    >
                      {requestPath(collection, requestId) ?? requestId}
                    </button>
                  </li>
                {/each}
              </ul>
            </details>
          </li>
        {/each}
      </ul>
    {/if}

    {#if table.names.length > 0}
      <VariableTable
        {table}
        active={environment?.id ?? null}
        onedit={(environmentId) => workspace.editEnvironment(id, environmentId)}
        onadd={(environmentId) => void workspace.newEnvironment(id, environmentId)}
      />
    {:else}
      <p class="environment-area__note">{i18n.t('env.no_variables')}</p>
    {/if}

    <BuiltInValues onmanual={() => void workspace.explainVariables()} />

    <div class="environment-area__more">
      <section class="environment-area__section">
        <h3 class="environment-area__subtitle">{i18n.t('variables.readers')}</h3>
        <p class="environment-area__note">{i18n.t('variables.readers_intro')}</p>
        <LinkButton onclick={() => void workspace.recipients.explain()}>
          {i18n.t('recipients.explain')}
        </LinkButton>
        {#if table.recipients}
          {@const { own, recipients } = table.recipients}
          {#if recipients.length > 0}
            <ul class="environment-area__recipients">
              {#each recipients as key (key)}
                <li class="environment-area__recipient">
                  <Icon name="key" />
                  <code class="environment-area__key" title={key}>{key}</code>
                  {#if key === own}
                    <span class="environment-area__you">{i18n.t('recipients.you')}</span>
                  {/if}
                </li>
              {/each}
            </ul>
          {:else}
            <p class="environment-area__note">{i18n.t('variables.no_readers')}</p>
          {/if}
        {/if}
        <div>
          <Button onclick={() => void workspace.recipients.open(id)}>
            {i18n.t('variables.change_readers')}
          </Button>
        </div>
      </section>

      {#if explained !== null}
        <section class="environment-area__section">
          <h3 class="environment-area__subtitle">{i18n.t('variables.which')}</h3>
          <p class="environment-area__note">
            {i18n.t(tab ? 'variables.which_request' : 'variables.which_intro', {
              name: explained,
              request: tab?.draft.name ?? '',
            })}
          </p>
          <ol class="environment-area__steps">
            {#each steps as step, index (index)}
              <li
                class="environment-area__step"
                class:environment-area__step--wins={step === winner}
              >
                {place(step)}: {step.value ?? i18n.t('variables.not_set')}
              </li>
            {/each}
          </ol>
          <p class="environment-area__result" role="status">
            {#if winner}
              {i18n.t('variables.sent')} <code>{winner.value}</code>
            {:else}
              {i18n.t('variables.not_sent')}
            {/if}
          </p>
        </section>
      {/if}
    </div>
  </form>
{/if}

<style>
  .environment-area {
    height: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: var(--space-m);
    padding: var(--space-l);
    overflow-y: auto;
  }

  .environment-area__header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-s);
  }

  .environment-area__heading {
    flex: 1;
    min-width: 220px;
  }

  .environment-area__title {
    margin: 0;
    font-size: var(--font-size-l);
    overflow-wrap: anywhere;
  }

  .environment-area__subtitle {
    margin: 0;
    font-size: inherit;
  }

  .environment-area__note {
    margin: 0;
    color: var(--color-muted);
    line-height: 1.5;
  }

  .environment-area__error {
    margin: 0;
    color: var(--color-error);
  }

  .environment-area__missing {
    flex: none;
    max-height: 200px;
    margin: 0;
    padding: var(--space-s) var(--space-m);
    overflow-y: auto;
    list-style: none;
    border-radius: var(--radius);
    background: var(--color-error-bg);
    color: var(--color-error);
    line-height: 1.7;
  }

  .environment-area__requests {
    margin: 0;
    padding: 0 0 var(--space-xs) var(--space-l);
    list-style: none;
  }

  .environment-area__link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--color-text);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  .environment-area__more {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: var(--space-l);
  }

  .environment-area__section {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
  }

  .environment-area__recipients,
  .environment-area__steps {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .environment-area__recipient {
    display: flex;
    align-items: center;
    gap: var(--space-s);
    padding: var(--space-s) 0;
    border-bottom: 1px solid var(--color-border);
  }

  .environment-area__key {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--font-size-s);
  }

  .environment-area__you {
    padding: 0 6px;
    border-radius: 9px;
    background: var(--color-raised);
    font-size: var(--font-size-s);
  }

  .environment-area__steps {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-xs);
  }

  .environment-area__step {
    display: flex;
    align-items: center;
    max-width: 100%;
    padding: 2px var(--space-s);
    border: 1px solid transparent;
    border-radius: 6px;
    background: var(--color-raised);
    color: var(--color-muted);
    font-size: var(--font-size-s);
    overflow-wrap: anywhere;
  }

  .environment-area__step--wins {
    border-color: currentColor;
    color: var(--color-link);
    font-weight: 600;
  }

  .environment-area__step + .environment-area__step::before {
    content: '›';
    margin-right: var(--space-s);
    color: var(--color-muted);
  }

  .environment-area__result {
    margin: 0;
    overflow-wrap: anywhere;
  }
</style>
