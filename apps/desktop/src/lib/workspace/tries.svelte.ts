// Trying values: the backend sends a saved request once per value, each
// time with the value at the chosen place. The table shows which answers
// stand out.

import type { Api } from '../api';
import { toUserText } from '../errors';
import {
  type Measured,
  type Outlier,
  type ValuesForm,
  outliers,
  placeKey,
  valuesOf,
} from '../tries';
import type {
  AppEvent,
  RunOutcome,
  RunResult,
  RunStop,
  TreeItemView,
  TryPlaceView,
  UserText,
} from '../types';
import type { CollectionsState } from './collections.svelte';
import type { EnvironmentChoice } from './environments.svelte';
import type { RunTarget } from './runner.svelte';
import { wholeNumber } from './runner.svelte';
import type { TabsState } from './tabs.svelte';

export interface TriesForm extends ValuesForm {
  /** The request to send; empty: none chosen. */
  requestId: string;
  /** Key of the place the values go to. */
  place: string;
  delayMs: string;
}

/** One value and what came back. */
export interface TryEntry {
  runId: number;
  requestId: string;
  value: string;
  result: RunResult;
  outcome: RunOutcome;
}

export interface TryRow {
  entry: TryEntry;
  measured: Measured;
  outlier: Outlier;
}

export interface RequestChoice {
  id: string;
  path: string;
  method: string;
}

/** Enough that no server is flooded by accident. */
const DEFAULT_DELAY = '100';

function emptyForm(requestId: string): TriesForm {
  return {
    requestId,
    place: '',
    kind: 'range',
    list: '',
    from: '1',
    to: '20',
    step: '1',
    delayMs: DEFAULT_DELAY,
  };
}

function requestsIn(
  items: readonly TreeItemView[],
  around: readonly string[] = [],
): RequestChoice[] {
  return items.flatMap((item) => {
    const names = [...around, item.name];
    if (item.kind === 'folder') return requestsIn(item.items, names);
    return [{ id: item.id, path: names.join(' / '), method: item.method }];
  });
}

function measure({ result, outcome }: TryEntry): Measured {
  const responded = result.outcome.kind === 'response';
  return {
    status: result.outcome.kind === 'response' ? result.outcome.status : null,
    elapsedMs: result.outcome.kind === 'response' ? result.outcome.elapsedMs : 0,
    sizeBytes: responded && outcome.kind === 'completed' ? outcome.sizeBytes : 0,
  };
}

function standsOut({ outlier }: TryRow): boolean {
  return outlier.status || outlier.size || outlier.time;
}

export class TriesState {
  shown = $state<RunTarget | null>(null);
  form = $state<TriesForm>(emptyForm(''));
  /** Where values can go in the chosen request. */
  places = $state<TryPlaceView[]>([]);
  running = $state<number | null>(null);
  total = $state(0);
  // Raw: up to a thousand responses, never changed.
  entries = $state.raw<TryEntry[]>([]);
  selectedRun = $state<number | null>(null);
  finished = $state(false);
  stopped = $state<RunStop | null>(null);
  error = $state<UserText | null>(null);
  onlyNotable = $state(false);
  readonly #all: TryRow[] = $derived.by(() => {
    const measured = this.entries.map(measure);
    const found = outliers(measured);
    return this.entries.map((entry, index) => ({
      entry,
      measured: measured[index]!,
      outlier: found[index]!,
    }));
  });

  /** What the run on its way or shown sends. */
  #sent: { requestId: string; values: string[] } = { requestId: '', values: [] };
  readonly #api: Api;
  readonly #collections: CollectionsState;
  readonly #tabs: TabsState;
  readonly #environments: EnvironmentChoice;

  constructor(
    api: Api,
    collections: CollectionsState,
    tabs: TabsState,
    environments: EnvironmentChoice,
  ) {
    this.#api = api;
    this.#collections = collections;
    this.#tabs = tabs;
    this.#environments = environments;
  }

  get rows(): TryRow[] {
    return this.onlyNotable ? this.#all.filter(standsOut) : this.#all;
  }

  /** How many results stand out. */
  get notable(): number {
    return this.#all.filter(standsOut).length;
  }

  get selected(): TryEntry | undefined {
    return this.entries.find((entry) => entry.runId === this.selectedRun);
  }

  /** The requests of the shown collection. */
  get requests(): RequestChoice[] {
    return requestsIn(this.#collections.find(this.shown?.collectionId ?? '')?.items ?? []);
  }

  get request(): RequestChoice | undefined {
    return this.requests.find(({ id }) => id === this.form.requestId);
  }

  /** Shows `target`; the last tries of the same one stay, running ones too. */
  async open(target: RunTarget): Promise<void> {
    if (this.running !== null) return;
    const shown = this.shown;
    if (shown?.collectionId !== target.collectionId || shown.itemId !== target.itemId) {
      this.shown = target;
      const isRequest = this.requests.some(({ id }) => id === target.itemId);
      this.form = emptyForm(isRequest ? target.itemId : '');
      this.entries = [];
      this.selectedRun = null;
      this.finished = false;
      this.stopped = null;
    }
    // Also for the same one: the request may have been changed.
    await this.loadPlaces();
  }

  /** Reads where values can go in the chosen request. */
  async loadPlaces(): Promise<void> {
    this.error = null;
    const { requestId } = this.form;
    const collectionId = this.shown?.collectionId;
    if (!collectionId || !requestId) {
      this.places = [];
      return;
    }
    try {
      const answer = await this.#api.query({ type: 'tryPlaces', collectionId, requestId });
      if (answer.type !== 'tryPlaces') throw new Error(`unexpected answer ${answer.type}`);
      if (this.form.requestId !== requestId) return;
      this.places = answer.places;
      const keys = answer.places.map(({ place }) => placeKey(place));
      if (!keys.includes(this.form.place)) this.form.place = keys[0] ?? '';
    } catch (error) {
      this.places = [];
      this.error = toUserText(error);
    }
  }

  async start(): Promise<void> {
    const target = this.shown;
    if (!target || this.running !== null) return;
    this.error = null;
    const { requestId } = this.form;
    const chosen = this.places.find(({ place }) => placeKey(place) === this.form.place);
    if (!requestId || !chosen) {
      this.error = { key: 'tries.nothing_chosen', args: {} };
      return;
    }
    const values = valuesOf(this.form);
    if (!Array.isArray(values)) {
      this.error = values;
      return;
    }
    const delayMs = wholeNumber(this.form.delayMs);
    if (delayMs === undefined) {
      this.error = { key: 'runner.invalid_delay', args: {} };
      return;
    }
    const collection = this.#collections.find(target.collectionId);
    try {
      const ack = await this.#api.execute({
        type: 'startTries',
        collectionId: target.collectionId,
        settings: {
          requestId,
          environmentId: this.#environments.of(collection)?.id ?? null,
          place: chosen.place,
          values,
          delayMs: delayMs ?? 0,
        },
      });
      if (ack.type !== 'collectionRunStarted') throw new Error(`unexpected answer ${ack.type}`);
      this.#sent = { requestId, values };
      this.running = ack.collectionRunId;
      this.total = ack.total;
      this.entries = [];
      this.selectedRun = null;
      this.stopped = null;
      this.finished = false;
    } catch (error) {
      this.error = toUserText(error);
    }
  }

  /** Stops after the request on its way. */
  async cancel(): Promise<void> {
    if (this.running === null) return;
    try {
      await this.#api.execute({ type: 'cancelCollectionRun', collectionRunId: this.running });
    } catch (error) {
      this.error = toUserText(error);
    }
  }

  handle(event: AppEvent): void {
    if (event.type === 'valueTried' && event.collectionRunId === this.running) {
      const { runId, result, outcome } = event;
      const { requestId, values } = this.#sent;
      const value = values[result.iteration - 1] ?? '';
      this.entries = [...this.entries, { runId, requestId, value, result, outcome }];
    } else if (event.type === 'collectionRunFinished' && event.collectionRunId === this.running) {
      this.running = null;
      this.finished = true;
      this.stopped = event.stopped ?? null;
    }
  }

  /** Opens the request in a tab with this response. */
  async openEntry(entry: TryEntry): Promise<void> {
    if (!this.shown) return;
    try {
      await this.#tabs.openWithOutcome(this.shown.collectionId, entry);
    } catch (error) {
      this.error = toUserText(error);
    }
  }
}
