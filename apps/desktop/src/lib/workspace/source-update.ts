// Updating an imported collection from a newer version of its source: a URL
// or a file. What the user changed stays; a list tells what happened.

import type { Api } from '../api';
import { toUserText } from '../errors';
import type { CollectionView, CommandAck } from '../types';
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
}

/** Asks for the address (the last one is suggested) and updates from there. */
export async function updateFromUrl(
  context: UpdateContext,
  collection: CollectionView,
): Promise<void> {
  const { api, dialogs } = context;
  await run(context, async () => {
    const source = await api.query({ type: 'importSource', collectionId: collection.id });
    if (source.type !== 'importSource') throw new Error(`unexpected answer ${source.type}`);
    const url = await dialogs.askText(
      { key: 'update.title_url', args: { name: collection.name } },
      { key: 'import.url_label', args: {} },
      source.url ?? '',
    );
    if (!url) return null;
    return withLogin(dialogs, (login) => api.updateFromUrl(collection.id, url, login));
  });
}

/** Lets the user choose a file and updates from it. */
export async function updateFromFile(
  context: UpdateContext,
  collection: CollectionView,
): Promise<void> {
  await run(context, async () => {
    const file = await context.api.pickFile(updateOptions());
    if (!file) return null;
    return context.api.execute({ type: 'updateCollection', collectionId: collection.id, file });
  });
}

/** Runs an update (`null` if cancelled), shows the result and what changed. */
async function run(
  { dialogs, collections, refreshTabs }: UpdateContext,
  update: () => Promise<CommandAck | null>,
): Promise<void> {
  collections.error = null;
  try {
    const ack = await update();
    if (!ack) return;
    if (ack.type !== 'collectionUpdated') throw new Error(`unexpected answer ${ack.type}`);
    collections.apply(ack.collection);
    await refreshTabs(ack.collection.id);
    await dialogs.inform(
      { key: 'update.done', args: {} },
      { key: ack.notes.length > 0 ? 'update.intro' : 'update.up_to_date', args: {} },
      ack.notes,
    );
  } catch (error) {
    collections.error = toUserText(error);
  }
}
