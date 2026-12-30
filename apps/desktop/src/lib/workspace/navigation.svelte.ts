// Where the user is: the area chosen in the rail and the collection chosen
// in the header. Without a choice every open collection is shown.

import type { CollectionView } from '../types';
import type { CollectionsState } from './collections.svelte';
import type { RequestTab } from './request-tab.svelte';
import type { TabsState } from './tabs.svelte';

export type Area = 'requests' | 'flows' | 'runs' | 'environments' | 'history';

export class Navigation {
  area = $state<Area>('requests');
  #chosen = $state<string | null>(null);
  readonly #collections: CollectionsState;
  readonly #tabs: TabsState;

  constructor(collections: CollectionsState, tabs: TabsState) {
    this.#collections = collections;
    this.#tabs = tabs;
  }

  /** The chosen collection's id; `null` for all (also once it is closed). */
  get chosen(): string | null {
    return this.#chosen !== null && this.#collections.find(this.#chosen) ? this.#chosen : null;
  }

  /** The collections in the tree. */
  get shown(): CollectionView[] {
    const { collections } = this.#collections;
    return this.chosen === null
      ? collections
      : collections.filter((collection) => collection.id === this.chosen);
  }

  /** The collection that flows and runs are about: chosen, else of the active tab, else the first. */
  get current(): CollectionView | undefined {
    const saved = this.#tabs.active?.saved;
    return (
      (this.chosen === null ? undefined : this.#collections.find(this.chosen)) ??
      (saved ? this.#collections.find(saved.collectionId) : undefined) ??
      this.#collections.collections[0]
    );
  }

  /** An area of its own instead of the request tabs is shown. */
  get besideRequests(): boolean {
    return this.area === 'flows' || this.area === 'runs' || this.area === 'environments';
  }

  choose(collectionId: string | null): void {
    this.#chosen = collectionId;
  }

  /** A tab came to the front: a choice of one collection moves on to the tab's. */
  follow(tab: RequestTab | null | undefined): void {
    if (this.chosen !== null && tab?.saved) this.#chosen = tab.saved.collectionId;
  }
}
