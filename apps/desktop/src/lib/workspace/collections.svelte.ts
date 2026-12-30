// The open collections: their trees as the backend reports them, and which
// folders to open again on the next start.

import { SvelteSet } from 'svelte/reactivity';

import type { Api } from '../api';
import { toUserText } from '../errors';
import { type KeyValueStorage, readJson, writeJson } from '../storage';
import type { ChangedCollection, CollectionView, Command, UserText } from '../types';

const STORAGE_KEY = 'openCollections';
const RECENT_KEY = 'recentCollections';
/** How many collections the start page remembers. */
const RECENT_COUNT = 8;

/** A collection that was open before. */
export interface RecentCollection {
  root: string;
  name: string;
}

function isRecentList(value: unknown): value is RecentCollection[] {
  return (
    Array.isArray(value) &&
    value.every(
      (entry: Partial<RecentCollection> | null) =>
        typeof entry?.root === 'string' && typeof entry.name === 'string',
    )
  );
}

function isPathList(value: unknown): value is string[] {
  return Array.isArray(value);
}

export class CollectionsState {
  collections = $state<CollectionView[]>([]);
  /** Collections on disk that were opened, the last one first. */
  recent = $state<RecentCollection[]>([]);
  /** Why the last collection command failed. */
  error = $state<UserText | null>(null);

  /** Called with every tree that is taken over. */
  onapplied: (collection: CollectionView) => void = () => {};

  readonly #api: Api;
  readonly #storage: KeyValueStorage | null;
  /** Collections whose last reload failed: reported once, not on every try. */
  readonly #unreadable = new SvelteSet<string>();

  constructor(api: Api, storage: KeyValueStorage | null) {
    this.#api = api;
    this.#storage = storage;
    this.recent = readJson(storage, RECENT_KEY, [], isRecentList);
  }

  /** Takes a collection off the list of recent ones; its files stay. */
  forget(root: string): void {
    this.#setRecent(this.recent.filter((entry) => entry.root !== root));
  }

  /** Puts a collection that was just opened on top; one that is open keeps its place. */
  #remember({ root, name, temporary }: CollectionView, opened: boolean): void {
    if (temporary) return;
    const known = this.recent.find((entry) => entry.root === root);
    if (known && !opened) {
      if (known.name === name) return;
      this.#setRecent(this.recent.map((entry) => (entry === known ? { root, name } : entry)));
      return;
    }
    const others = this.recent.filter((entry) => entry.root !== root);
    this.#setRecent([{ root, name }, ...others].slice(0, RECENT_COUNT));
  }

  #setRecent(recent: RecentCollection[]): void {
    this.recent = recent;
    writeJson(this.#storage, RECENT_KEY, recent);
  }

  find(collectionId: string): CollectionView | undefined {
    return this.collections.find((collection) => collection.id === collectionId);
  }

  /** Opens the collections of the last session; ones that fail are dropped. */
  async restore(): Promise<void> {
    for (const path of this.#storedPaths()) {
      await this.run({ type: 'openCollection', path });
    }
    this.#persist();
  }

  /**
   * Runs a collection command and takes over the tree it answers with.
   * Resolves to the changed collection, or `null` if the command failed
   * (then `error` says why).
   */
  async run(command: Command): Promise<ChangedCollection | null> {
    this.error = null;
    try {
      const ack = await this.#api.execute(command);
      if (ack.type !== 'collectionChanged') {
        throw new Error(`unexpected answer ${ack.type}`);
      }
      this.apply(ack.collection);
      return { collection: ack.collection, createdId: ack.createdId ?? null };
    } catch (error) {
      this.error = toUserText(error);
      return null;
    }
  }

  /**
   * Reads a collection from disk again: files may have changed outside the
   * app (an editor, `git pull`). Resolves to whether the tree changed.
   */
  async reload(collectionId: string): Promise<boolean> {
    const before = this.find(collectionId);
    if (!before) return false;
    try {
      const ack = await this.#api.execute({ type: 'openCollection', path: before.root });
      if (ack.type !== 'collectionChanged') throw new Error(`unexpected answer ${ack.type}`);
      this.#unreadable.delete(collectionId);
      // Changed in the app or closed meanwhile: that is newer.
      if (this.find(collectionId) !== before || ack.collection.id !== collectionId) return false;
      if (JSON.stringify(ack.collection) === JSON.stringify(before)) return false;
      this.apply(ack.collection);
      return true;
    } catch (error) {
      if (!this.#unreadable.has(collectionId)) this.error = toUserText(error);
      this.#unreadable.add(collectionId);
      return false;
    }
  }

  async close(collectionId: string): Promise<void> {
    this.error = null;
    try {
      await this.#api.execute({ type: 'closeCollection', collectionId });
    } catch (error) {
      // Already closed in the backend: still remove it here.
      this.error = toUserText(error);
    }
    this.collections = this.collections.filter((collection) => collection.id !== collectionId);
    this.#persist();
  }

  /** Takes over a collection tree (adds it if it is new). */
  apply(collection: CollectionView): void {
    const index = this.collections.findIndex((open) => open.id === collection.id);
    if (index < 0) this.collections.push(collection);
    else this.collections[index] = collection;
    this.#remember(collection, index < 0);
    this.#persist();
    this.onapplied(collection);
  }

  #storedPaths(): string[] {
    return readJson(this.#storage, STORAGE_KEY, [], isPathList).filter(
      (path) => typeof path === 'string',
    );
  }

  /** Remembers the saved collections; unsaved ones end with the app. */
  #persist(): void {
    writeJson(
      this.#storage,
      STORAGE_KEY,
      this.collections
        .filter((collection) => !collection.temporary)
        .map((collection) => collection.root),
    );
  }
}
