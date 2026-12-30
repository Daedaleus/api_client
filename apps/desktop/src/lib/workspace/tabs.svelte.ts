// The open tabs – requests, and pages of collections and folders: opening saved requests, sending, saving, and routing
// run results to the tab that started the run.

import type { Api } from '../api';
import { toUserText } from '../errors';
import type { AppEvent, CollectionView, OutgoingRequest, RunOutcome, SendContext } from '../types';
import { DefaultsTab } from './defaults-tab.svelte';
import { RequestTab } from './request-tab.svelte';
import { isEmptyScratch, type StoredPage, type StoredSession } from './session';
import { SocketsState } from './socket.svelte';
import { requestIds } from './tree';

/** A request, or the page of a collection or folder. */
export type AnyTab = RequestTab | DefaultsTab;

/** How many closed requests can be opened again. */
const CLOSED_TABS = 20;

export class TabsState {
  /** All tabs as they are shown. */
  all = $state<AnyTab[]>([]);
  activeKey = $state<string | null>(null);

  /** WebSocket connections of the tabs. */
  readonly sockets: SocketsState;
  /** Called when a request was opened, so that it is shown. */
  onopened: () => void = () => {};
  readonly #api: Api;
  /** Results that arrived before their acknowledgement; never rendered, so not reactive. */
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  readonly #early = new Map<number, RunOutcome>();

  /** Requests the user closed, the last one at the end. */
  #closed = $state<RequestTab[]>([]);

  constructor(api: Api) {
    this.#api = api;
    this.sockets = new SocketsState(api);
  }

  /** The tabs of requests. */
  get tabs(): RequestTab[] {
    return this.all.filter((tab) => tab instanceof RequestTab);
  }

  /** The pages of collections and folders. */
  get pages(): DefaultsTab[] {
    return this.all.filter((tab) => tab instanceof DefaultsTab);
  }

  /** The request in front, if it is one. */
  get active(): RequestTab | null {
    return this.tabs.find((tab) => tab.key === this.activeKey) ?? null;
  }

  /** The page in front, if it is one. */
  get page(): DefaultsTab | null {
    return this.pages.find((page) => page.key === this.activeKey) ?? null;
  }

  /** The collection that the tab in front belongs to. */
  get collectionId(): string | null {
    return this.active?.saved?.collectionId ?? this.page?.place.collectionId ?? null;
  }

  activate(key: string): void {
    this.activeKey = key;
  }

  /** Shows the tab `by` places further, from the last on to the first. */
  step(by: 1 | -1): void {
    const count = this.all.length;
    const index = this.all.findIndex((tab) => tab.key === this.activeKey);
    const next = this.all[(index + by + count) % count];
    if (next) this.activeKey = next.key;
  }

  openScratch(): RequestTab {
    const tab = RequestTab.scratch();
    this.add(tab);
    return tab;
  }

  /** Opens a new, unsaved request to `url`. */
  openRequest(method: string, url: string): void {
    const tab = this.openScratch();
    tab.draft.method = method;
    tab.draft.url = url;
  }

  /** Activates the tab of a saved request, loading it if it is not open yet. */
  async openSaved(collectionId: string, requestId: string): Promise<void> {
    const open = this.tabs.find((tab) => tab.isFor(collectionId, requestId));
    if (open) {
      this.activeKey = open.key;
      this.onopened();
      return;
    }
    const result = await this.#api.query({ type: 'request', collectionId, requestId });
    if (result.type !== 'request') {
      throw new Error(`unexpected answer ${result.type}`);
    }
    this.add(new RequestTab(result.request, { collectionId, requestId }));
  }

  /** Opens a saved request with the response a run got for it. */
  async openWithOutcome(
    collectionId: string,
    { requestId, runId, outcome }: { requestId: string; runId: number; outcome: RunOutcome },
  ): Promise<void> {
    await this.openSaved(collectionId, requestId);
    const tab = this.active;
    if (!tab) return;
    tab.outcome = outcome;
    tab.outcomeRun = runId;
  }

  /** Closes a tab. Without any tab the start page is shown. */
  close(key: string): void {
    const index = this.all.findIndex((tab) => tab.key === key);
    const tab = this.all[index];
    if (!tab) return;
    if (tab instanceof RequestTab) void this.sockets.close(tab);
    this.all.splice(index, 1);
    if (this.activeKey === key) {
      this.activeKey = (this.all[index] ?? this.all[index - 1])?.key ?? null;
    }
  }

  /** Closes a tab for the user, who can open it again. */
  dismiss(key: string): void {
    const tab = this.all.find((tab) => tab.key === key);
    this.close(key);
    if (tab instanceof RequestTab && !isEmptyScratch(tab)) {
      this.#closed = [...this.#closed, tab].slice(-CLOSED_TABS);
    }
  }

  get canReopen(): boolean {
    return this.#closed.length > 0;
  }

  /** Opens the request closed last again; one that was never saved with its draft. */
  async reopen(): Promise<void> {
    const tab = this.#closed.pop();
    if (!tab) return;
    if (tab.saved) await this.openSaved(tab.saved.collectionId, tab.saved.requestId);
    else this.add(tab);
  }

  /** Closes the tabs of a collection that is closed. */
  closeCollection(collectionId: string): void {
    for (const tab of this.all.filter((tab) => tab.isFor(collectionId))) {
      this.close(tab.key);
    }
  }

  /** Closes tabs whose request no longer exists in the collection. */
  closeMissing(collection: CollectionView): void {
    const existing = requestIds(collection);
    for (const tab of this.tabs.filter((tab) => tab.isFor(collection.id))) {
      if (!existing.has(tab.saved?.requestId ?? '')) this.close(tab.key);
    }
  }

  /**
   * Reads the requests of a collection's tabs again after its files changed.
   * Tabs with unsaved changes stay as they are, and so do tabs whose request
   * is gone or unreadable: closing them could lose work.
   */
  async refresh(collectionId: string): Promise<void> {
    await Promise.all(
      this.tabs
        .filter((tab) => tab.isFor(collectionId))
        .map((tab) => {
          const requestId = tab.saved!.requestId;
          const read = async () => {
            const result = await this.#api.query({ type: 'request', collectionId, requestId });
            if (result.type !== 'request') throw new Error(`unexpected answer ${result.type}`);
            return result.request;
          };
          return tab.refresh(read).catch(() => {});
        }),
    );
  }

  renamed(collectionId: string, requestId: string, name: string): void {
    this.tabs.find((tab) => tab.isFor(collectionId, requestId))?.renamed(name);
  }

  /**
   * Opens the tabs of the last session (see `session.ts`): saved requests
   * that still exist, with their unsaved draft, and scratch requests.
   */
  async restore(
    session: StoredSession,
    isOpen: (collectionId: string) => boolean,
    pageOf: (page: StoredPage) => DefaultsTab | null,
  ): Promise<void> {
    const restored: AnyTab[] = [];
    for (const stored of session.tabs) {
      if (stored.page) {
        const page = pageOf(stored.page);
        if (page) restored.push(page);
        continue;
      }
      if (stored.saved === null) {
        if (stored.draft) restored.push(new RequestTab(stored.draft, null));
        continue;
      }
      const { collectionId, requestId } = stored.saved;
      if (!isOpen(collectionId)) continue;
      try {
        const result = await this.#api.query({ type: 'request', collectionId, requestId });
        if (result.type !== 'request') continue;
        const tab = new RequestTab(result.request, { collectionId, requestId });
        // Unsaved changes come back as unsaved changes.
        if (stored.draft) tab.draft = { ...stored.draft, readOnly: result.request.readOnly };
        restored.push(tab);
      } catch {
        // Gone since (deleted, moved out): not restored.
      }
    }
    if (restored.length === 0) return;
    this.all = [...this.all, ...restored];
    this.activeKey = (restored[session.active] ?? restored[0])!.key;
  }

  /** Brings `tab` (e.g. an imported request) to the front, opening it if needed. */
  add(tab: AnyTab): void {
    if (!this.all.some((open) => open.key === tab.key)) this.all.push(tab);
    this.activeKey = tab.key;
    this.onopened();
  }

  /**
   * A tab's request as it is sent. `{{variables}}` come from its own
   * variables and, with a `context`, from its collection, folders and
   * environment.
   */
  outgoing(tab: RequestTab, context: SendContext | null = null): OutgoingRequest {
    return {
      method: tab.draft.method,
      url: tab.draft.url,
      headers: tab.draft.headers,
      body: tab.draft.body,
      variables: tab.draft.variables,
      auth: tab.draft.auth,
      certificateCheck: tab.draft.certificateCheck,
      transport: tab.draft.transport,
      scripts: tab.draft.scripts,
      pathParams: tab.draft.pathParams,
      context,
    };
  }

  /** Sends a tab's request (see `outgoing`). */
  async send(tab: RequestTab, context: SendContext | null = null): Promise<void> {
    tab.error = null;
    try {
      const ack = await this.#api.execute({ type: 'sendRequest', ...this.outgoing(tab, context) });
      if (ack.type !== 'runStarted') {
        throw new Error(`unexpected answer ${ack.type}`);
      }
      const early = this.#early.get(ack.runId);
      this.#early.clear();
      if (early) {
        tab.finish(ack.runId, early);
      } else {
        tab.pendingRun = ack.runId;
      }
    } catch (error) {
      tab.error = toUserText(error);
    }
  }

  /** Saves a saved request's tab; resolves to the collection as it is now. */
  async save(tab: RequestTab): Promise<CollectionView | null> {
    if (!tab.saved) return null;
    tab.error = null;
    tab.saving = true;
    try {
      const ack = await this.#api.execute({
        type: 'saveRequest',
        collectionId: tab.saved.collectionId,
        request: tab.draft,
      });
      if (ack.type !== 'collectionChanged') {
        throw new Error(`unexpected answer ${ack.type}`);
      }
      tab.draft.name = tab.draft.name.trim();
      tab.markSaved();
      return ack.collection;
    } catch (error) {
      tab.error = toUserText(error);
      return null;
    } finally {
      tab.saving = false;
    }
  }

  /** Routes a run result to the tab waiting for it and socket events to their connection. */
  handle(event: AppEvent): void {
    if ('socketId' in event) this.sockets.handle(event);
    if (event.type !== 'runFinished') return;
    const tab = this.tabs.find((tab) => tab.pendingRun === event.runId);
    if (tab) {
      tab.finish(event.runId, event.outcome);
    } else {
      this.#early.set(event.runId, event.outcome);
    }
  }
}
