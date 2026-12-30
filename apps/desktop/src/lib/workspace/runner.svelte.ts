// The collection runner: sends the requests of a collection or folder one
// after another in the backend, shows each result as it arrives and opens a
// result's request with its response. A single result can be repeated with
// its data. A run goes on while another area is shown.

import type { Api } from '../api';
import { toUserText } from '../errors';
import { i18n } from '../i18n/i18n.svelte';
import type {
  AppEvent,
  CollectionRunSettings,
  RunOutcome,
  RunResult,
  RunStop,
  UserText,
} from '../types';
import type { CollectionsState } from './collections.svelte';
import type { EnvironmentChoice } from './environments.svelte';
import type { TabsState } from './tabs.svelte';

/** What a run covers: a collection (its own id as `itemId`) or a folder. */
/** What the runs area does. */
export type RunMode = 'run' | 'compare' | 'try';

export interface RunTarget {
  collectionId: string;
  itemId: string;
  name: string;
}

/** The settings as the form edits them (numbers as typed). */
export interface RunnerForm {
  /** Empty: once per data row. */
  iterations: string;
  dataFile: string | null;
  delayMs: string;
  stopOnFailure: boolean;
  allowErrorStatus: boolean;
  /** Responses must keep to the imported description. */
  checkSchema: boolean;
}

/** One result of the run. */
export interface RunEntry {
  /** The sending, so the tab can save its body or keep it as example. */
  runId: number;
  requestId: string;
  result: RunResult;
  outcome: RunOutcome;
}

/** The results of one request, one per iteration. */
export interface RunRow {
  requestId: string;
  method: string;
  path: string[];
  /** By number of the iteration. */
  cells: Map<number, RunEntry>;
}

/** Status codes from here on count as failed, unless allowed. */
const FIRST_ERROR_STATUS = 400;
/** The data files a run reads. */
const DATA_EXTENSIONS = ['csv', 'json'];

function emptyForm(): RunnerForm {
  return {
    iterations: '',
    dataFile: null,
    delayMs: '0',
    stopOnFailure: false,
    allowErrorStatus: false,
    checkSchema: false,
  };
}

/** Whether `result` passed, as the backend counts it. */
export function passed(result: RunResult, allowErrorStatus: boolean): boolean {
  const responded =
    result.outcome.kind === 'response' &&
    (allowErrorStatus || result.outcome.status < FIRST_ERROR_STATUS);
  return responded && result.tests.every((test) => test.passed);
}

/** A whole number from `text` (empty: `null`), or `undefined` if it is none. */
export function wholeNumber(text: string): number | null | undefined {
  const trimmed = text.trim();
  if (trimmed === '') return null;
  return /^\d{1,9}$/.test(trimmed) ? Number(trimmed) : undefined;
}

export class RunnerState {
  /** What the area runs. */
  shown = $state<RunTarget | null>(null);
  form = $state<RunnerForm>(emptyForm());
  /** The run on its way, if any. */
  running = $state<number | null>(null);
  /** How many requests the run sends if nothing stops it. */
  total = $state(0);
  entries = $state<RunEntry[]>([]);
  /** The result whose details are shown (its `runId`). */
  selectedRun = $state<number | null>(null);
  /** The result that is being repeated (its `runId`). */
  repeating = $state<number | null>(null);
  /** Why the last run ended early, if it did. */
  stopped = $state<RunStop | null>(null);
  /** The last run is over. */
  finished = $state(false);
  error = $state<UserText | null>(null);

  readonly #api: Api;
  readonly #collections: CollectionsState;
  readonly #tabs: TabsState;
  /** The target of the last run, so reopening shows its results. */
  #last: RunTarget | null = null;
  /** The settings of the last run, for repeating one of its results. */
  #lastSettings: CollectionRunSettings | null = null;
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

  /** The result whose details are shown. */
  get selected(): RunEntry | undefined {
    return this.entries.find((entry) => entry.runId === this.selectedRun);
  }

  /** The results as a table: a row per request, in the order they were sent. */
  get rows(): RunRow[] {
    // Built anew for each reader, never changed afterwards.
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    const rows = new Map<string, RunRow>();
    for (const entry of this.entries) {
      const { requestId, result } = entry;
      let row = rows.get(requestId);
      if (!row) {
        // eslint-disable-next-line svelte/prefer-svelte-reactivity
        row = { requestId, method: result.method, path: result.path, cells: new Map() };
        rows.set(requestId, row);
      }
      row.cells.set(result.iteration, entry);
    }
    return [...rows.values()];
  }

  /** The numbers of the iterations with results. */
  get iterations(): number[] {
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    return [...new Set(this.entries.map((entry) => entry.result.iteration))].sort((a, b) => a - b);
  }

  /** Results that passed and failed so far. */
  get counts(): { passed: number; failed: number } {
    const passedCount = this.entries.filter((entry) => this.passed(entry)).length;
    return { passed: passedCount, failed: this.entries.length - passedCount };
  }

  passed(entry: RunEntry): boolean {
    return passed(entry.result, this.#lastSettings?.allowErrorStatus ?? false);
  }

  /**
   * Shows `target`; for the target of the last run its settings and results
   * stay, and while another one runs, that is shown.
   */
  open(target: RunTarget): void {
    const same =
      this.#last?.collectionId === target.collectionId && this.#last.itemId === target.itemId;
    if (!same && this.running === null) {
      this.form = emptyForm();
      this.entries = [];
      this.selectedRun = null;
      this.finished = false;
      this.stopped = null;
      this.#last = null;
    }
    this.error = null;
    this.shown = same || this.running === null ? target : this.#last;
  }

  async pickDataFile(): Promise<void> {
    const file = await this.#api.pickFile({
      title: i18n.t('runner.data_file'),
      filters: [{ name: i18n.t('runner.data_files'), extensions: DATA_EXTENSIONS }],
    });
    if (file) this.form.dataFile = file;
  }

  clearDataFile(): void {
    this.form.dataFile = null;
  }

  /** Starts a run with the form's settings. */
  async start(): Promise<void> {
    const target = this.shown;
    if (!target || this.running !== null) return;
    const settings = this.#settings(target);
    if (!settings) return;
    const total = await this.#run(target, settings);
    if (total === null) return;
    this.#last = target;
    this.#lastSettings = settings;
    this.total = total;
    this.entries = [];
    this.selectedRun = null;
    this.stopped = null;
    this.finished = false;
  }

  /** Sends one result's request again, with the data of its iteration. */
  async repeat(entry: RunEntry): Promise<void> {
    if (!this.#last || !this.#lastSettings || this.running !== null) return;
    const { environmentId } = this.#environment(this.#last);
    const started = await this.#run(this.#last, {
      ...this.#lastSettings,
      environmentId,
      itemId: entry.requestId,
      onlyIteration: entry.result.iteration,
    });
    if (started !== null) this.repeating = entry.runId;
  }

  /** Starts a run; how many requests it sends, or `null` (with an error). */
  async #run(target: RunTarget, settings: CollectionRunSettings): Promise<number | null> {
    this.error = null;
    try {
      const ack = await this.#api.execute({
        type: 'startCollectionRun',
        collectionId: target.collectionId,
        settings,
      });
      if (ack.type !== 'collectionRunStarted') throw new Error(`unexpected answer ${ack.type}`);
      this.running = ack.collectionRunId;
      return ack.total;
    } catch (error) {
      this.error = toUserText(error);
      return null;
    }
  }

  #environment({ collectionId }: RunTarget): { environmentId: string | null } {
    const collection = this.#collections.find(collectionId);
    return { environmentId: this.#environments.of(collection)?.id ?? null };
  }

  /** Stops the run after the request on its way. */
  async cancel(): Promise<void> {
    if (this.running === null) return;
    try {
      await this.#api.execute({ type: 'cancelCollectionRun', collectionRunId: this.running });
    } catch (error) {
      this.error = toUserText(error);
    }
  }

  /** Takes the results and the end of the run on its way. */
  handle(event: AppEvent): void {
    if (event.type === 'collectionRunProgress' && event.collectionRunId === this.running) {
      const entry = {
        runId: event.runId,
        requestId: event.requestId,
        result: event.result,
        outcome: event.outcome,
      };
      const repeated = this.entries.findIndex(({ runId }) => runId === this.repeating);
      if (repeated < 0) {
        this.entries.push(entry);
      } else {
        this.entries[repeated] = entry;
        this.selectedRun = entry.runId;
      }
    } else if (event.type === 'collectionRunFinished' && event.collectionRunId === this.running) {
      this.running = null;
      this.finished = true;
      // How a repeated request went says nothing about the run before.
      if (this.repeating === null) this.stopped = event.stopped ?? null;
      this.repeating = null;
    }
  }

  /** Opens the result's request in a tab with this response. */
  async openEntry(entry: RunEntry): Promise<void> {
    const target = this.#last;
    if (!target) return;
    try {
      await this.#tabs.openWithOutcome(target.collectionId, entry);
    } catch (error) {
      this.error = toUserText(error);
    }
  }

  /** The form as the backend takes it; `null` (with an error) if a number is wrong. */
  #settings(target: RunTarget): CollectionRunSettings | null {
    const iterations = wholeNumber(this.form.iterations);
    const delayMs = wholeNumber(this.form.delayMs);
    if (iterations === undefined || iterations === 0) {
      this.error = { key: 'runner.invalid_iterations', args: {} };
      return null;
    }
    if (delayMs === undefined) {
      this.error = { key: 'runner.invalid_delay', args: {} };
      return null;
    }
    return {
      itemId: target.itemId,
      ...this.#environment(target),
      iterations,
      dataFile: this.form.dataFile,
      delayMs: delayMs ?? 0,
      stopOnFailure: this.form.stopOnFailure,
      allowErrorStatus: this.form.allowErrorStatus,
      checkSchema: this.form.checkSchema,
    };
  }
}
