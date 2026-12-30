// Updating an imported collection from a newer version of its source: a URL
// or a file. First it is only compared; the user looks at what would change,
// decides where both sides changed something, and then takes it over.

import type { Api } from '../api';
import { toUserText } from '../errors';
import type { CollectionView, CommandAck, UpdateNote, UserText } from '../types';
import type { CollectionsState } from './collections.svelte';
import type { Dialogs } from './dialogs.svelte';
import { updateOptions } from './import-source';
import { withLogin } from './login';

/** What an update works with. */
export interface UpdateContext {
  api: Api;
  dialogs: Dialogs;
  collections: CollectionsState;
  /** Shows the new contents in the open tabs of the collection. */
  refreshTabs(collectionId: string): Promise<void>;
  /** There is something to look at. */
  onshow(): void;
  /** The user is done with it. */
  onclose(): void;
}

/** A field both sides changed. */
export interface Conflict extends UpdateNote {
  requestId: string;
  field: NonNullable<UpdateNote['field']>;
}

function isConflict(note: UpdateNote): note is Conflict {
  return note.kind === 'conflict' && note.requestId !== null && note.field !== null;
}

function keyOf(conflict: Conflict): string {
  return `${conflict.requestId}/${conflict.field}`;
}

export class SourceUpdate {
  /** What the update would do. */
  notes = $state<UpdateNote[]>([]);
  /** Address or file it was compared with. */
  source = $state('');
  /** It is being written. */
  busy = $state(false);
  error = $state<UserText | null>(null);
  /** Conflicts where the source's version is wanted. */
  #taken = $state<Record<string, boolean>>({});
  #collectionId = $state<string | null>(null);
  readonly #context: UpdateContext;

  constructor(context: UpdateContext) {
    this.#context = context;
  }

  /** The collection to update; none if there is no update or it was closed. */
  get collection(): CollectionView | undefined {
    return this.#collectionId === null
      ? undefined
      : this.#context.collections.find(this.#collectionId);
  }

  get conflicts(): Conflict[] {
    return this.notes.filter(isConflict);
  }

  /** What is taken over without asking. */
  get changes(): UpdateNote[] {
    return this.notes.filter((note) => note.kind !== 'conflict' && note.kind !== 'gone');
  }

  /** Requests that are no longer in the source. */
  get gone(): UpdateNote[] {
    return this.notes.filter((note) => note.kind === 'gone');
  }

  /** How many changes will be written. */
  get count(): number {
    return this.changes.length + this.conflicts.filter((conflict) => this.takes(conflict)).length;
  }

  /** Whether the source's version of `conflict` is wanted. */
  takes(conflict: Conflict): boolean {
    return this.#taken[keyOf(conflict)] === true;
  }

  decide(conflict: Conflict, take: boolean): void {
    this.#taken[keyOf(conflict)] = take;
  }

  /** Asks for the address (the last one is suggested) and compares with it. */
  async fromUrl(collection: CollectionView): Promise<void> {
    const { api, dialogs } = this.#context;
    await this.#check(collection, async () => {
      const source = await api.query({ type: 'importSource', collectionId: collection.id });
      if (source.type !== 'importSource') throw new Error(`unexpected answer ${source.type}`);
      const url = await dialogs.askText(
        { key: 'update.title_url', args: { name: collection.name } },
        { key: 'import.url_label', args: {} },
        source.url ?? '',
      );
      if (!url) return null;
      const ack = await withLogin(dialogs, (login) =>
        api.checkUpdateFromUrl(collection.id, url, login),
      );
      return ack && { ack, source: withoutLogin(url) };
    });
  }

  /** Lets the user choose a file and compares with it. */
  async fromFile(collection: CollectionView): Promise<void> {
    const { api } = this.#context;
    await this.#check(collection, async () => {
      const file = await api.pickFile(updateOptions());
      if (!file) return null;
      const ack = await api.execute({ type: 'checkUpdate', collectionId: collection.id, file });
      return { ack, source: file };
    });
  }

  /** Writes the update with the user's decisions. */
  async apply(): Promise<void> {
    const collection = this.collection;
    if (!collection || this.busy) return;
    this.busy = true;
    this.error = null;
    try {
      await this.#write(collection.id);
      this.close();
    } catch (error) {
      this.error = toUserText(error);
    } finally {
      this.busy = false;
    }
  }

  /** Leaves everything as it is. */
  close(): void {
    this.#collectionId = null;
    this.notes = [];
    this.#context.onclose();
  }

  /** Runs a comparison (`null` if cancelled) and shows what it found. */
  async #check(
    collection: CollectionView,
    compare: () => Promise<{ ack: CommandAck; source: string } | null>,
  ): Promise<void> {
    const { collections, dialogs, onshow } = this.#context;
    collections.error = null;
    try {
      const found = await compare();
      if (!found) return;
      const { ack, source } = found;
      if (ack.type !== 'updateChecked') throw new Error(`unexpected answer ${ack.type}`);
      this.notes = ack.notes;
      this.#taken = {};
      this.error = null;
      if (ack.notes.length === 0) {
        // Nothing to look at; the source is remembered for the next time.
        this.#collectionId = null;
        await this.#write(collection.id);
        await dialogs.inform(
          { key: 'update.done', args: {} },
          { key: 'update.up_to_date', args: {} },
          [],
        );
        return;
      }
      this.#collectionId = collection.id;
      this.source = source;
      onshow();
    } catch (error) {
      collections.error = toUserText(error);
    }
  }

  async #write(collectionId: string): Promise<void> {
    const { api, collections, refreshTabs } = this.#context;
    const taken = this.conflicts
      .filter((conflict) => this.takes(conflict))
      .map(({ requestId, field }) => ({ requestId, field }));
    const ack = await api.execute({ type: 'applyUpdate', collectionId, taken });
    if (ack.type !== 'collectionUpdated') throw new Error(`unexpected answer ${ack.type}`);
    collections.apply(ack.collection);
    await refreshTabs(collectionId);
  }
}

/** `url` as it may be shown: without a user name and password in it. */
function withoutLogin(url: string): string {
  return url.replace(/^(\w+:\/\/)[^/?#]*@/, '$1');
}
