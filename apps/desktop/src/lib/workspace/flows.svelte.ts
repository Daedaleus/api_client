// The flows of a collection: tests over several requests, one TypeScript
// file each. The dialog lists them, edits one with checker and completion,
// and runs one or all in the backend. A run goes on while the dialog is
// hidden; opening it again for the same collection shows its results.

import { SvelteMap } from 'svelte/reactivity';

import type { Api } from '../api';
import { toUserText } from '../errors';
import type { AppEvent, EnvironmentDraft, FlowResult, RunOutcome, UserText } from '../types';
import type { CollectionsState } from './collections.svelte';
import type { Dialogs } from './dialogs.svelte';
import type { TabsState } from './tabs.svelte';
import type { ScriptNames } from '../script-names';
import { scopeInfo } from '../variables';
import { firstRequestPath, requestNames } from './tree';

/** What a new flow starts with; `{request}` is a request of the collection. */
const TEMPLATE = `test('responds', async () => {
  const res = await send({request});
  expect(res.status).toBe(200);
});
`;

/** Sent by the example if the collection has no request yet. */
const EXAMPLE_PATH = 'Folder/Request';

export interface FlowsShown {
  collectionId: string;
  name: string;
}

/** A request a flow sent, with what a tab shows of it. */
interface SentRequest {
  requestId: string;
  outcome: RunOutcome;
}

export class FlowsState {
  /** The collection whose flows are shown, if the dialog is open. */
  shown = $state<FlowsShown | null>(null);
  /** The flow in the editor, if any. */
  selected = $state<string | null>(null);
  source = $state('');
  environmentId = $state<string | null>(null);
  /** The run on its way, if any. */
  running = $state<number | null>(null);
  /** How many flows it runs. */
  total = $state(0);
  results = $state<FlowResult[]>([]);
  /** The last run was stopped by the user. */
  cancelled = $state(false);
  error = $state<UserText | null>(null);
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

  constructor(api: Api, collections: CollectionsState, tabs: TabsState, dialogs: Dialogs) {
    this.#api = api;
    this.#collections = collections;
    this.#tabs = tabs;
    this.#dialogs = dialogs;
  }

  /** The names of the collection's flows. */
  get names(): string[] {
    return this.shown ? (this.#collections.find(this.shown.collectionId)?.flows ?? []) : [];
  }

  get environments(): EnvironmentDraft[] {
    return this.shown ? (this.#collections.find(this.shown.collectionId)?.environments ?? []) : [];
  }

  /** What the flow can name: the collection's requests and variables. */
  get scriptNames(): ScriptNames {
    const collection = this.shown && this.#collections.find(this.shown.collectionId);
    if (!collection) return { requests: [], variables: [] };
    const environment = this.environments.find(({ id }) => id === this.environmentId);
    const variables = scopeInfo([
      { source: 'collection', variables: collection.variables },
      { source: 'environment', variables: environment?.variables ?? [] },
    ]);
    return { requests: requestNames(collection), variables: [...variables.keys()] };
  }

  get dirty(): boolean {
    return this.selected !== null && this.source !== this.#saved;
  }

  /** Opens the dialog; while flows of another collection run, it shows those. */
  async open(target: FlowsShown, environmentId: string | null): Promise<void> {
    if (this.running !== null && this.#lastCollection !== target.collectionId) {
      const busy = this.#collections.find(this.#lastCollection ?? '');
      if (busy) target = { collectionId: busy.id, name: busy.name };
    } else if (this.#lastCollection !== target.collectionId) {
      this.results = [];
      this.cancelled = false;
      this.#lastCollection = target.collectionId;
      this.environmentId = environmentId;
    }
    this.error = null;
    this.#edit(null, '');
    this.shown = target;
    // Files added outside the app show up, too.
    await this.#try(async () => {
      const result = await this.#api.query({
        type: 'collection',
        collectionId: target.collectionId,
      });
      if (result.type === 'collection') this.#collections.apply(result.collection);
    });
    const first = this.names[0];
    if (first !== undefined) await this.#load(first);
  }

  /** Hides the dialog (asks first if the flow is not saved); a run goes on. */
  async close(): Promise<void> {
    if (!(await this.#mayLeave())) return;
    this.shown = null;
    this.error = null;
    this.#edit(null, '');
  }

  /** Shows a flow in the editor. */
  async select(name: string): Promise<void> {
    if (name === this.selected || !(await this.#mayLeave())) return;
    await this.#load(name);
  }

  /** Creates a flow with an example that sends the collection's first request. */
  async create(): Promise<void> {
    const target = this.shown;
    if (!target || !(await this.#mayLeave())) return;
    const name = await this.#dialogs.askName({ key: 'flows.new_title', args: {} });
    if (!name) return;
    const collection = this.#collections.find(target.collectionId);
    const request = (collection && firstRequestPath(collection)) ?? EXAMPLE_PATH;
    const source = TEMPLATE.replace('{request}', () => JSON.stringify(request));
    await this.#try(async () => {
      const ack = await this.#api.execute({
        type: 'createFlow',
        collectionId: target.collectionId,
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
    if (!shown || selected === null) return false;
    return this.#try(async () => {
      await this.#api.execute({
        type: 'saveFlow',
        collectionId: shown.collectionId,
        name: selected,
        source,
      });
      this.#saved = source;
    });
  }

  /** Moves the flow in the editor to the trash, after asking. */
  async remove(): Promise<void> {
    const { shown, selected } = this;
    if (!shown || selected === null) return;
    const sure = await this.#dialogs.confirm(
      { key: 'flows.delete_title', args: { name: selected } },
      { key: 'flows.delete_message', args: {} },
    );
    if (!sure) return;
    await this.#try(async () => {
      const ack = await this.#api.execute({
        type: 'deleteFlow',
        collectionId: shown.collectionId,
        name: selected,
      });
      if (ack.type !== 'collectionChanged') throw new Error(`unexpected answer ${ack.type}`);
      this.#collections.apply(ack.collection);
      this.#edit(null, '');
    });
    const first = this.names[0];
    if (this.selected === null && first !== undefined) await this.#load(first);
  }

  /** Runs the flow in the editor (`'selected'`) or all; saves it first. */
  async run(which: 'selected' | 'all'): Promise<void> {
    const { shown } = this;
    if (!shown || this.running !== null) return;
    if (this.dirty && !(await this.save())) return;
    await this.#try(async () => {
      const ack = await this.#api.execute({
        type: 'startFlowRun',
        collectionId: shown.collectionId,
        environmentId: this.environmentId,
        name: which === 'selected' ? this.selected : null,
      });
      if (ack.type !== 'collectionRunStarted') throw new Error(`unexpected answer ${ack.type}`);
      this.running = ack.collectionRunId;
      this.total = ack.total;
      this.results = [];
      this.#sent.clear();
      this.cancelled = false;
      this.#lastCollection = shown.collectionId;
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

  /** Opens a sent request in a tab with its response; the dialog hides. */
  async openRequest(runId: number | null): Promise<void> {
    const sent = runId === null ? undefined : this.#sent.get(runId);
    const collectionId = this.#lastCollection;
    if (runId === null || !sent || !collectionId || !(await this.#mayLeave())) return;
    await this.#try(async () => {
      await this.#tabs.openSaved(collectionId, sent.requestId);
      const tab = this.#tabs.active;
      if (tab) {
        tab.outcome = sent.outcome;
        tab.outcomeRun = runId;
      }
      this.shown = null;
      this.#edit(null, '');
    });
  }

  async #load(name: string): Promise<void> {
    const { shown } = this;
    if (!shown) return;
    await this.#try(async () => {
      const result = await this.#api.query({
        type: 'flow',
        collectionId: shown.collectionId,
        name,
      });
      if (result.type !== 'flow') throw new Error(`unexpected answer ${result.type}`);
      this.#edit(name, result.source);
    });
  }

  #edit(name: string | null, source: string): void {
    this.selected = name;
    this.source = source;
    this.#saved = source;
  }

  /** Whether unsaved changes may be dropped (asks if there are any). */
  async #mayLeave(): Promise<boolean> {
    if (!this.dirty) return true;
    return this.#dialogs.confirm(
      { key: 'dialog.discard', args: {} },
      { key: 'dialog.discard_message', args: {} },
    );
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
