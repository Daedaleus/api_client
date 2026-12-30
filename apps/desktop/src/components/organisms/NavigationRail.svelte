<script lang="ts">
  import Icon, { type IconName } from '../atoms/Icon.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { Workspace } from '../../lib/workspace/workspace.svelte';

  let { workspace }: { workspace: Workspace } = $props();

  let area = $derived(workspace.navigation.area);
  let collection = $derived(workspace.navigation.current);
</script>

{#snippet item(
  /** Icon, and how tests find the entry. */
  icon: IconName,
  label: string,
  onclick: () => void,
  current = false,
  disabled = false,
)}
  <button
    type="button"
    data-area={icon}
    class="navigation-rail__item"
    class:navigation-rail__item--current={current}
    aria-current={current ? 'page' : undefined}
    {disabled}
    title={disabled ? i18n.t('nav.needs_collection') : undefined}
    {onclick}
  >
    <Icon name={icon} size={20} />
    {label}
  </button>
{/snippet}

<nav class="navigation-rail" aria-label={i18n.t('nav.title')}>
  {@render item(
    'requests',
    i18n.t('nav.requests'),
    () => workspace.go('requests'),
    area === 'requests',
  )}
  {@render item(
    'flows',
    i18n.t('nav.flows'),
    () => void workspace.showArea('flows'),
    area === 'flows',
    !collection,
  )}
  {@render item(
    'runs',
    i18n.t('nav.runs'),
    () => void workspace.showArea('runs'),
    area === 'runs',
    !collection,
  )}
  {@render item(
    'environments',
    i18n.t('env.label'),
    () => workspace.go('environments'),
    area === 'environments',
    !collection,
  )}
  {@render item(
    'history',
    i18n.t('history.title'),
    () => workspace.go('history'),
    area === 'history',
  )}
  {#if workspace.sourceUpdate.collection}
    <!-- Only while there is an update to look at, to find back to it. -->
    {@render item('update', i18n.t('nav.update'), () => workspace.go('update'), area === 'update')}
  {/if}
  <div class="navigation-rail__end">
    {@render item('settings', i18n.t('settings.title'), () => void workspace.settings.open())}
  </div>
</nav>

<style>
  .navigation-rail {
    display: flex;
    flex-direction: column;
    gap: var(--space-xs);
    padding: var(--space-s);
    overflow-y: auto;
    background: var(--color-bg);
    border-right: 1px solid var(--color-border);
  }

  .navigation-rail__item {
    width: 100%;
    min-height: 52px;
    padding: var(--space-xs) 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-xs);
    border: 0;
    border-radius: var(--radius);
    background: transparent;
    color: var(--color-muted);
    font-size: 11px;
    cursor: pointer;
  }

  .navigation-rail__item:hover:enabled,
  .navigation-rail__item--current {
    background: var(--color-raised);
    color: var(--color-text);
  }

  .navigation-rail__item--current {
    box-shadow: inset 0 -2px 0 var(--color-accent);
  }

  .navigation-rail__item:disabled {
    cursor: default;
    opacity: 0.5;
  }

  .navigation-rail__end {
    margin-top: auto;
  }
</style>
