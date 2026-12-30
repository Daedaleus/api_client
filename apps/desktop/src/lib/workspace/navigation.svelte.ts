// Where the user is: the area chosen in the rail, the collection that
// flows, runs and environments are about, and what the project chosen in the
// header leaves of the open collections.

import type { CollectionView } from '../types';
import type { CollectionsState } from './collections.svelte';
import type { ProjectsState } from './projects.svelte';
import type { RequestTab } from './request-tab.svelte';
import type { TabsState } from './tabs.svelte';

export type Area = 'requests' | 'flows' | 'runs' | 'environments' | 'history' | 'update';

export class Navigation {
  area = $state<Area>('requests');
  #chosen = $state<string | null>(null);
  readonly #collections: CollectionsState;
  readonly #projects: ProjectsState;
  readonly #tabs: TabsState;

  constructor(collections: CollectionsState, projects: ProjectsState, tabs: TabsState) {
    this.#collections = collections;
    this.#projects = projects;
    this.#tabs = tabs;
  }

  /** The open collections of the chosen project; all without one. */
  get available(): CollectionView[] {
    return this.#collections.collections.filter((collection) => this.#projects.shows(collection));
  }

  /** The available collection with this id. */
  find(collectionId: string | null | undefined): CollectionView | undefined {
    return this.available.find((collection) => collection.id === collectionId);
  }

  /** The id of the collection chosen for the areas; `null` without a choice (also once it is closed). */
  get chosen(): string | null {
    return this.find(this.#chosen)?.id ?? null;
  }

  /** The collection that the areas are about: chosen, else of the active tab, else the first. */
  get current(): CollectionView | undefined {
    return (
      this.find(this.chosen) ??
      this.find(this.#tabs.active?.saved?.collectionId) ??
      this.available[0]
    );
  }

  /** An area of its own instead of the request tabs is shown. */
  get besideRequests(): boolean {
    return this.area !== 'requests' && this.area !== 'history';
  }

  choose(collectionId: string | null): void {
    this.#chosen = collectionId;
  }

  /** A tab came to the front: a choice moves on to the tab's. */
  follow(tab: RequestTab | null | undefined): void {
    if (this.chosen !== null && tab?.saved) this.#chosen = tab.saved.collectionId;
  }
}
