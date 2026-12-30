<script lang="ts">
  import CollectionPicker from '../molecules/CollectionPicker.svelte';
  import EnvironmentPicker from '../molecules/EnvironmentPicker.svelte';
  import MenuButton from '../molecules/MenuButton.svelte';
  import Icon from '../atoms/Icon.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import { projectMenu } from '../../lib/workspace/menus';
  import type { Workspace } from '../../lib/workspace/workspace.svelte';

  let { workspace }: { workspace: Workspace } = $props();

  let collections = $derived(workspace.navigation.available);
  let project = $derived(workspace.projects.current);
  // An unsaved request belongs to no collection: no environment applies to it.
  let collection = $derived(workspace.environmentCollection);
</script>

<header class="app-header">
  <!-- CDog is short for Courierdog: the full name shows on hover. -->
  <span class="app-header__title" title={i18n.t('app.full_name')}>{i18n.t('app.title')}</span>
  <MenuButton
    text={project?.name ?? i18n.t('project.none')}
    label={project?.root ?? i18n.t('project.choose')}
    items={projectMenu(workspace)}
  />
  {#if collections.length > 0}
    <CollectionPicker
      {collections}
      chosen={workspace.navigation.chosen}
      onchoose={(id) => void workspace.chooseCollection(id)}
    />
  {/if}
  <button type="button" class="app-header__search" onclick={() => (workspace.searching = true)}>
    <Icon name="search" />
    <span>{i18n.t('search.title')}</span>
    <kbd class="app-header__keys">{i18n.t('shortcut.search')}</kbd>
  </button>
  <div class="app-header__environment">
    {#if collection}
      {@const { id, environments } = collection}
      <EnvironmentPicker
        {environments}
        chosen={workspace.environments.of(collection)?.id ?? null}
        onchoose={(environmentId) => workspace.environments.choose(id, environmentId)}
        onedit={(environmentId) => workspace.editEnvironment(id, environmentId)}
        onnew={() => workspace.newEnvironment(id)}
        onrecipients={() => workspace.recipients.open(id)}
      />
    {/if}
  </div>
</header>

<style>
  .app-header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-s) var(--space-m);
    min-height: 48px;
    padding: var(--space-s) var(--space-m);
    background: var(--color-bg);
    border-bottom: 1px solid var(--color-border);
  }

  .app-header__title {
    font-weight: 700;
    font-size: var(--font-size-l);
  }

  .app-header__search {
    flex: 1 1 200px;
    max-width: 480px;
    height: 32px;
    margin: 0 auto;
    padding: 0 var(--space-m);
    display: flex;
    align-items: center;
    gap: var(--space-s);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-surface);
    color: var(--color-muted);
    cursor: pointer;
  }

  .app-header__keys {
    margin-left: auto;
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
  }

  /* Keeps its place, so the search does not jump between tabs. */
  .app-header__environment {
    min-width: 260px;
    display: flex;
    justify-content: flex-end;
  }
</style>
