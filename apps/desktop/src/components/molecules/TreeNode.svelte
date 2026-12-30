<script lang="ts">
  import Icon from '../atoms/Icon.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import MethodBadge from '../atoms/MethodBadge.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { TreeItemView } from '../../lib/types';
  import type { Workspace } from '../../lib/workspace/workspace.svelte';
  import { treeItemMenu } from '../../lib/workspace/menus';
  import { dropPosition } from '../../lib/workspace/tree';
  import ContextMenu from './ContextMenu.svelte';
  import MenuButton from './MenuButton.svelte';
  import TreeNode from './TreeNode.svelte';

  interface Props {
    item: TreeItemView;
    collectionId: string;
    workspace: Workspace;
    depth: number;
    /** Shown unfolded whatever the user chose (while the tree is filtered). */
    open?: boolean;
  }

  let { item, collectionId, workspace, depth, open = false }: Props = $props();

  let folded = $state(false);
  let expanded = $derived(open || !folded);
  let active = $derived(
    (item.kind === 'request' ? workspace.tabs.active : workspace.tabs.page)?.isFor(
      collectionId,
      item.id,
    ) === true,
  );
  /** The flow in the editor can send this request. */
  let insertable = $derived(
    item.kind === 'request' &&
      workspace.navigation.area === 'flows' &&
      workspace.flows.shown === collectionId &&
      workspace.flows.selected !== null,
  );
  let drag = $derived(workspace.drag);
  let dragged = $derived(drag.source?.item.id === item.id);
  /** Where a dragged item would land on this row. */
  let drop = $derived(
    drag.target?.item.id === item.id && drag.target.collectionId === collectionId
      ? drag.target.position
      : null,
  );

  function press(event: PointerEvent) {
    if (event.button !== 0) return;
    drag.press(collectionId, item, event.clientX, event.clientY);
  }

  function hover(event: PointerEvent) {
    if (!drag.source) return;
    const row = event.currentTarget as HTMLElement;
    const bounds = row.getBoundingClientRect();
    drag.hover({
      collectionId,
      item,
      position: dropPosition(event.clientY - bounds.top, bounds.height, item.kind === 'folder'),
    });
  }

  /** Shows the folder's page and what is in it. */
  function openFolder() {
    folded = false;
    workspace.defaults.open(collectionId, item.id);
  }

  /** A click that ends a drag does not open or fold the item. */
  function guard(action: () => void) {
    if (!drag.consumesClick) action();
  }
</script>

<li class="tree-node">
  <ContextMenu
    label={i18n.t('menu.more', { name: item.name })}
    items={() => treeItemMenu(workspace, collectionId, item)}
  >
    <div
      class="tree-node__row"
      class:tree-node__row--active={active}
      class:tree-node__row--dragged={dragged}
      class:tree-node__row--drop-before={drop === 'before'}
      class:tree-node__row--drop-after={drop === 'after'}
      class:tree-node__row--drop-inside={drop === 'inside'}
      style:--depth={depth}
      onpointerdown={press}
      onpointermove={hover}
      role="presentation"
    >
      {#if item.kind === 'folder'}
        <button
          type="button"
          class="tree-node__chevron"
          class:tree-node__chevron--open={expanded}
          aria-label={i18n.t('tree.fold', { name: item.name })}
          aria-expanded={expanded}
          onclick={() => guard(() => (folded = !folded))}
        >
          <Icon name="chevron" size={12} />
        </button>
        <button
          type="button"
          class="tree-node__main tree-node__main--folder"
          aria-current={active ? 'page' : undefined}
          onclick={() => guard(openFolder)}
        >
          <span class="tree-node__name">{item.name}</span>
        </button>
      {:else}
        <button
          type="button"
          class="tree-node__main"
          aria-current={active ? 'page' : undefined}
          onclick={() => guard(() => workspace.openRequest(collectionId, item.id))}
        >
          <MethodBadge method={item.method} />
          <span class="tree-node__name">{item.name}</span>
        </button>
      {/if}
      {#if item.readOnly}
        <span class="tree-node__note">{i18n.t('collection.read_only')}</span>
      {/if}
      {#if insertable}
        <IconButton
          icon="plus"
          label={i18n.t('flows.insert', { name: item.name })}
          onclick={() => workspace.flows.insertRequest(item.id)}
        />
      {/if}
      <span class="tree-node__actions">
        <MenuButton
          icon="more"
          label={i18n.t('menu.more', { name: item.name })}
          items={treeItemMenu(workspace, collectionId, item)}
        />
      </span>
    </div>
  </ContextMenu>
  {#if item.kind === 'folder' && expanded && item.items.length > 0}
    <ul class="tree-node__children">
      {#each item.items as child (child.id)}
        <TreeNode item={child} {collectionId} {workspace} depth={depth + 1} {open} />
      {/each}
    </ul>
  {/if}
</li>

<style>
  .tree-node {
    list-style: none;
  }

  .tree-node__children {
    margin: 0;
    padding: 0;
  }

  .tree-node__row--dragged {
    opacity: 0.5;
  }

  .tree-node__row--drop-before {
    box-shadow: inset 0 2px 0 var(--color-accent);
  }

  .tree-node__row--drop-after {
    box-shadow: inset 0 -2px 0 var(--color-accent);
  }

  .tree-node__row--drop-inside {
    outline: 2px solid var(--color-focus);
    outline-offset: -2px;
  }

  .tree-node__row {
    display: flex;
    align-items: center;
    gap: var(--space-xs);
    padding-left: calc(var(--depth) * 14px);
    border-radius: 6px;
  }

  .tree-node__row:hover,
  .tree-node__row--active {
    background: var(--color-raised);
  }

  .tree-node__main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: var(--space-s);
    padding: 5px var(--space-s);
    border: 0;
    background: transparent;
    text-align: left;
    cursor: pointer;
  }

  .tree-node__name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tree-node__main--folder {
    padding-left: 0;
  }

  .tree-node__chevron {
    display: inline-flex;
    padding: 6px;
    border: 0;
    background: transparent;
    color: var(--color-muted);
    cursor: pointer;
    transition: transform 0.1s;
  }

  .tree-node__chevron--open {
    transform: rotate(90deg);
  }

  .tree-node__note {
    font-size: var(--font-size-s);
    color: var(--color-muted);
  }

  .tree-node__actions {
    display: flex;
    opacity: 0;
  }

  .tree-node__row:hover .tree-node__actions,
  .tree-node__row:focus-within .tree-node__actions {
    opacity: 1;
  }
</style>
