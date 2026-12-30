// Which collections are folded in the sidebar, remembered between starts.

import { SvelteSet } from 'svelte/reactivity';

import { readJson, writeJson, type KeyValueStorage } from '../storage';

const FOLDED_KEY = 'foldedCollections';

function isIdList(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((id) => typeof id === 'string');
}

export class Folding {
  readonly #storage: KeyValueStorage | null;
  readonly #folded: SvelteSet<string>;

  constructor(storage: KeyValueStorage | null) {
    this.#storage = storage;
    this.#folded = new SvelteSet(readJson(storage, FOLDED_KEY, [], isIdList));
  }

  isFolded(collectionId: string): boolean {
    return this.#folded.has(collectionId);
  }

  toggle(collectionId: string): void {
    if (!this.#folded.delete(collectionId)) this.#folded.add(collectionId);
    this.#remember();
  }

  /** Something in it is to be seen. */
  unfold(collectionId: string): void {
    if (this.#folded.delete(collectionId)) this.#remember();
  }

  #remember(): void {
    writeJson(this.#storage, FOLDED_KEY, [...this.#folded]);
  }
}
