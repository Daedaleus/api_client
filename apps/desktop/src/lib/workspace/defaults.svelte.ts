// Opens, saves and keeps up to date the pages of collections and folders
// (see `defaults-tab.svelte.ts`). A request's own variables, auth and so on
// are part of the request and saved with it.

import type { Api } from '../api';
import { toUserText } from '../errors';
import type { CollectionView, TreeItemView } from '../types';
import type { CollectionsState } from './collections.svelte';
import { DefaultsTab } from './defaults-tab.svelte';
import type { TabsState } from './tabs.svelte';
import type { FolderView } from './tree';

export class DefaultsState {
  readonly #api: Api;
  readonly #collections: CollectionsState;
  readonly #tabs: TabsState;

  constructor(api: Api, collections: CollectionsState, tabs: TabsState) {
    this.#api = api;
    this.#collections = collections;
    this.#tabs = tabs;
  }

  /** Shows the page of the collection (`itemId` = its id) or a folder. */
  open(collectionId: string, itemId: string): void {
    const open = this.#tabs.pages.find((page) => page.isFor(collectionId, itemId));
    const page = open ?? this.create(collectionId, itemId);
    if (page) this.#tabs.add(page);
  }

  /** A page that is not shown yet; `null` if there is no such folder. */
  create(collectionId: string, itemId: string): DefaultsTab | null {
    const collection = this.#collections.find(collectionId);
    const target = collection && find(collection, itemId);
    return target ? new DefaultsTab({ collectionId, itemId }, target) : null;
  }

  /** Saves a page; what is wrong is shown on it. */
  async save(page: DefaultsTab): Promise<void> {
    if (page.saving) return;
    page.error = null;
    page.saving = true;
    const sent = $state.snapshot(page.draft);
    try {
      const ack = await this.#api.execute({ type: 'saveDefaults', ...page.place, ...sent });
      if (ack.type !== 'collectionChanged') throw new Error(`unexpected answer ${ack.type}`);
      page.markSaved(sent);
      this.#collections.apply(ack.collection);
    } catch (error) {
      page.error = toUserText(error);
    } finally {
      page.saving = false;
    }
  }

  /**
   * A collection changed: its pages follow. A page whose folder is gone is
   * closed unless it has unsaved changes.
   */
  refresh(collection: CollectionView): void {
    for (const page of this.#tabs.pages.filter((page) => page.isFor(collection.id))) {
      const target = find(collection, page.place.itemId);
      if (target) page.refresh(target);
      else if (!page.dirty) this.#tabs.close(page.key);
    }
  }
}

function find(collection: CollectionView, id: string): CollectionView | FolderView | undefined {
  return id === collection.id ? collection : findFolder(collection.items, id);
}

function findFolder(items: TreeItemView[], id: string): FolderView | undefined {
  for (const item of items) {
    if (item.kind !== 'folder') continue;
    if (item.id === id) return item;
    const found = findFolder(item.items, id);
    if (found) return found;
  }
  return undefined;
}
