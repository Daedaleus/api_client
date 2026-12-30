// The flows of a collection: tests over several requests, one TypeScript
// file each. The area lists them, edits one with checker and completion,
// and runs one or all in the backend. Text and results stay while another
// area is shown; unsaved text also survives a restart.

import { SvelteMap } from 'svelte/reactivity';

import type { Api } from '../api';
import { toUserText } from '../errors';
import { type KeyValueStorage, readJson, writeJson } from '../storage';
import type { AppEvent, CollectionView, FlowResult, RunOutcome, UserText } from '../types';
import type { CollectionsState } from './collections.svelte';
import type { Dialogs } from './dialogs.svelte';
import type { EnvironmentChoice } from './environments.svelte';
import type { TabsState } from './tabs.svelte';
import type { ScriptNames } from '../script-names';
import { scopeInfo } from '../variables';
import { firstRequestPath, requestNames, requestPath } from './tree';

/** What a new flow starts with; `{request}` is a request of the collection. */
const TEMPLATE = `test('responds', async () => {
  const res = await send({request});
  expect(res.status).toBe(200);
});
`;

/** Sent by the example if the collection has no request yet. */
const EXAMPLE_PATH = 'Folder/Request';

/** Unsaved text per collection and flow. */
const DRAFTS_KEY = 'flowDrafts';

type Drafts = Record<string, string>;

function isDrafts(value: unknown): value is Drafts {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** What the area does with the editor of the flow. */
export interface FlowEditor {
  /** Adds a line of code at the cursor. */
  insertLine(code: string): void;
}

interface Parts {
  api: Api;
  collections: CollectionsState;
  tabs: TabsState;
  dialogs: Dialogs;
  environments: EnvironmentChoice;
  storage: KeyValueStorage | null;
}

/** A request a flow sent, with what a tab shows of it. */
interface SentRequest {
  requestId: string;
  outcome: RunOutcome;
}

export class FlowsState {
  /** Id of the collection whose flows are shown. */
  shown = $state<string | null>(null);
  /** The flow in the editor, if any. */
  selected = $state<string | null>(null);
  source = $state('');
  /** The run on its way, if any. */
  running = $state<number | null>(null);
  /** How many flows it runs. */
  total = $state(0);
  results = $state<FlowResult[]>([]);
  /** The last run was stopped by the user. */
  cancelled = $state(false);
  error = $state<UserText | null>(null);
  /** The editor on screen, if any. */
  editor: FlowEditor | undefined;
  /** The source as it is on disk. */
  #saved = $state('');
  /** The collection the results belong to. */
  #lastCollection: string | null = null;
  /** What the last run sent, by the number of its sending. */
  #sent = new SvelteMap<number, SentRequest>();

  readonly #api: Api;
  readonly #collections: CollectionsState;
  readonly #tabs: TabsState;
  readonly #dialogs: Dialogs;
  readonly #environments: EnvironmentChoice;
  readonly #storage: KeyValueStorage | null;

  constructor({ api, collections, tabs, dialogs, environments, storage }: Parts) {
    this.#api = api;
    this.#collections = collections;
    this.#tabs = tabs;
    this.#dialogs = dialogs;
    this.#environments = environments;
    this.#storage = storage;
  }

  /** The collection whose flows are shown, while it is open. */
  get collection(): CollectionView | undefined {
    return this.shown === null ? undefined : this.#collections.find(this.shown);
  }

  /** The names of the collection's flows. */
  get names(): string[] {
    return this.collection?.flows ?? [];
  }

  /** What the flow can name: the collection's requests and variables. */
  get scriptNames(): ScriptNames {
    const { collection } = this;
    if (!collection) return { requests: [], variables: [] };
    const variables = scopeInfo([
      { source: 'collection', variables: collection.variables },
      ...this.#environments
        .layers(collection)
        .map(({ variables }) => ({ source: 'environment' as const, variables })),
    ]);
    return {
      requests: requestNames(collection),
      variables: [...variables.keys()],
      xml: this.#lastCollection === collection.id ? this.#xmlResponses() : [],
    };
  }

  /** The XML answers of the last run. */
  #xmlResponses(): string[] {
    return [...this.#sent.values()].flatMap(({ outcome }) =>
      outcome.kind === 'completed' && outcome.body.xml ? [outcome.body.text] : [],
    );
  }

  get dirty(): boolean {
    return this.selected !== null && this.source !== this.#saved;
  }

  /** Shows the flows of a collection; while flows of another one run, those. */
  async open(collectionId: string): Promise<void> {
    if (this.running !== null && this.#collections.find(this.#lastCollection ?? '')) {
      collectionId = this.#lastCollection!;
    }
    this.error = null;
    if (this.shown !== collectionId) {
      if (!(await this.#mayLeave())) return;
      this.#edit(null, '');
      this.shown = collectionId;
    }
    if (this.#lastCollection !== collectionId) {
      this.results = [];
      this.cancelled = false;
      this.#lastCollection = collectionId;
    }
    // Files added or changed outside the app show up, too.
    await this.#try(async () => {
      const result = await this.#api.query({ type: 'collection', collectionId });
      if (result.type === 'collection') this.#collections.apply(result.collection);
    });
    if (this.dirty) return;
    const { names, selected } = this;
    const drafts = this.#drafts();
    const next =
      names.find((name) => name === selected) ??
      names.find((name) => this.#draftKey(name) in drafts) ??
      names[0];
    if (next === undefined) this.#edit(null, '');
    else await this.#load(next);
  }

  /** Adds a line that sends the request `requestId` to the flow in the editor. */
  insertRequest(requestId: string): void {
    const path = this.collection && requestPath(this.collection, requestId);
    if (path) this.editor?.insertLine(`await send(${JSON.stringify(path)});`);
  }

  /** Remembers unsaved text for the next start; nothing if all is saved. */
  rememberDraft(): void {
    if (this.selected === null) return;
    this.#keepDraft(this.selected, this.dirty ? this.source : null);
  }

  /** Shows a flow in the editor. */
  async select(name: string): Promise<void> {
    if (name === this.selected || !(await this.#mayLeave())) return;
    await this.#load(name);
  }

  /** Creates a flow with an example that sends the collection's first request. */
  async create(): Promise<void> {
    const collectionId = this.shown;
    if (collectionId === null || !(await this.#mayLeave())) return;
    const name = await this.#dialogs.askName({ key: 'flows.new_title', args: {} });
    if (!name) return;
    const request = (this.collection && firstRequestPath(this.collection)) ?? EXAMPLE_PATH;
    const source = TEMPLATE.replace('{request}', () => JSON.stringify(request));
    await this.#try(async () => {
      const ack = await this.#api.execute({
        type: 'createFlow',
        collectionId,
        name,
        source,
      });
      if (ack.type !== 'collectionChanged') throw new Error(`unexpected answer ${ack.type}`);
      this.#collections.apply(ack.collection);
      this.#edit(ack.createdId ?? null, source);
    });
  }

  /** Saves the flow in the editor; whether that worked. */
  async save(): Promise<boolean> {
    const { shown, selected, source } = this;
    if (shown === null || selected === null) return false;
    return this.#try(async () => {
      await this.#api.execute({
        type: 'saveFlow',
        collectionId: shown,
        name: selected,
        source,
      });
      this.#saved = source;
      this.#keepDraft(selected, null);
    });
  }

  /** Moves the flow in the editor to the trash, after asking. */
  async remove(): Promise<void> {
    const { shown, selected } = this;
    if (shown === null || selected === null) return;
    const sure = await this.#dialogs.confirm(
      { key: 'flows.delete_title', args: { name: selected } },
      { key: 'flows.delete_message', args: {} },
    );
    if (!sure) return;
    await this.#try(async () => {
      const ack = await this.#api.execute({
        type: 'deleteFlow',
        collectionId: shown,
        name: selected,
      });
      if (ack.type !== 'collectionChanged') throw new Error(`unexpected answer ${ack.type}`);
      this.#collections.apply(ack.collection);
      this.#keepDraft(selected, null);
      this.#edit(null, '');
    });
    const first = this.names[0];
    if (this.selected === null && first !== undefined) await this.#load(first);
  }

  /** Runs the flow in the editor (`'selected'`) or all; saves it first. */
  async run(which: 'selected' | 'all'): Promise<void> {
    const { shown } = this;
    if (shown === null || this.running !== null || this.names.length === 0) return;
    if (this.dirty && !(await this.save())) return;
    await this.#try(async () => {
      const ack = await this.#api.execute({
        type: 'startFlowRun',
        collectionId: shown,
        environmentId: this.#environments.of(this.collection)?.id ?? null,
        name: which === 'selected' ? this.selected : null,
      });
      if (ack.type !== 'collectionRunStarted') throw new Error(`unexpected answer ${ack.type}`);
      this.running = ack.collectionRunId;
      this.total = ack.total;
      this.results = [];
      this.#sent.clear();
      this.cancelled = false;
      this.#lastCollection = shown;
    });
  }

  async cancel(): Promise<void> {
    const { running } = this;
    if (running === null) return;
    await this.#try(async () => {
      await this.#api.execute({ type: 'cancelCollectionRun', collectionRunId: running });
    });
  }

  /** Takes the results and the end of the run on its way. */
  handle(event: AppEvent): void {
    if (event.type === 'flowRequestSent' && event.collectionRunId === this.running) {
      this.#sent.set(event.runId, { requestId: event.requestId, outcome: event.outcome });
    } else if (event.type === 'flowFinished' && event.collectionRunId === this.running) {
      this.results.push(event.result);
    } else if (event.type === 'collectionRunFinished' && event.collectionRunId === this.running) {
      this.running = null;
      this.cancelled = event.stopped === 'cancelled';
    }
  }

  /** Opens a sent request in a tab with its response. */
  async openRequest(runId: number | null): Promise<void> {
    const sent = runId === null ? undefined : this.#sent.get(runId);
    const collectionId = this.#lastCollection;
    if (runId === null || !sent || !collectionId) return;
    await this.#try(async () => {
      await this.#tabs.openSaved(collectionId, sent.requestId);
      const tab = this.#tabs.active;
      if (tab) {
        tab.outcome = sent.outcome;
        tab.outcomeRun = runId;
      }
    });
  }

  async #load(name: string): Promise<void> {
    const { shown } = this;
    if (shown === null) return;
    await this.#try(async () => {
      const result = await this.#api.query({
        type: 'flow',
        collectionId: shown,
        name,
      });
      if (result.type !== 'flow') throw new Error(`unexpected answer ${result.type}`);
      this.#edit(name, result.source);
      // Unsaved text of the last session comes back as unsaved.
      this.source = this.#drafts()[this.#draftKey(name)] ?? result.source;
    });
  }

  #edit(name: string | null, source: string): void {
    this.selected = name;
    this.source = source;
    this.#saved = source;
  }

  #drafts(): Drafts {
    return readJson(this.#storage, DRAFTS_KEY, {}, isDrafts);
  }

  #draftKey(name: string): string {
    return `${this.shown}/${name}`;
  }

  /** Stores the unsaved text of a flow, or forgets it (`null`). */
  #keepDraft(name: string, source: string | null): void {
    const drafts = this.#drafts();
    const key = this.#draftKey(name);
    if (source === null && !(key in drafts)) return;
    if (source === null) delete drafts[key];
    else drafts[key] = source;
    writeJson(this.#storage, DRAFTS_KEY, drafts);
  }

  /** Whether unsaved changes may be dropped (asks if there are any). */
  async #mayLeave(): Promise<boolean> {
    if (!this.dirty) return true;
    const sure = await this.#dialogs.confirm(
      { key: 'dialog.discard', args: {} },
      { key: 'dialog.discard_message', args: {} },
    );
    if (sure && this.selected !== null) this.#keepDraft(this.selected, null);
    return sure;
  }

  /** Runs `action`; a failure goes to `error`. */
  async #try(action: () => Promise<void>): Promise<boolean> {
    this.error = null;
    try {
      await action();
      return true;
    } catch (error) {
      this.error = toUserText(error);
      return false;
    }
  }
}
