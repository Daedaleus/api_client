// The collection runner: sends the requests of a collection or folder one
// after another in the backend, shows each result as it arrives and opens a
// result's request with its response. The dialog can be hidden while a run
// goes on; opening it again for the same collection or folder shows it.

import type { Api } from '../api';
import { toUserText } from '../errors';
import { i18n } from '../i18n/i18n.svelte';
import type {
  AppEvent,
  CollectionRunSettings,
  EnvironmentDraft,
  RunOutcome,
  RunResult,
  RunStop,
  UserText,
} from '../types';
import type { CollectionsState } from './collections.svelte';
import type { TabsState } from './tabs.svelte';

/** What a run covers: a collection (its own id as `itemId`) or a folder. */
export interface RunTarget {
  collectionId: string;
  itemId: string;
  name: string;
}

/** The settings as the dialog edits them (numbers as typed). */
export interface RunnerForm {
  environmentId: string | null;
  /** Empty: once per data row. */
  iterations: string;
  dataFile: string | null;
  delayMs: string;
  stopOnFailure: boolean;
  allowErrorStatus: boolean;
}

/** One result of the run. */
export interface RunEntry {
  /** The sending, so the tab can save its body or keep it as example. */
  runId: number;
  requestId: string;
  result: RunResult;
  outcome: RunOutcome;
}

/** Status codes from here on count as failed, unless allowed. */
const FIRST_ERROR_STATUS = 400;
/** The data files a run reads. */
const DATA_EXTENSIONS = ['csv', 'json'];

function emptyForm(environmentId: string | null): RunnerForm {
  return {
    environmentId,
    iterations: '',
    dataFile: null,
    delayMs: '0',
    stopOnFailure: false,
    allowErrorStatus: false,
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
function wholeNumber(text: string): number | null | undefined {
  const trimmed = text.trim();
  if (trimmed === '') return null;
  return /^\d{1,9}$/.test(trimmed) ? Number(trimmed) : undefined;
}

export class RunnerState {
  /** The dialog's run target, if the dialog is open. */
  shown = $state<RunTarget | null>(null);
  form = $state<RunnerForm>(emptyForm(null));
  /** The run on its way, if any. */
  running = $state<number | null>(null);
  /** How many requests the run sends if nothing stops it. */
  total = $state(0);
  entries = $state<RunEntry[]>([]);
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
  /** Whether the last run counted error statuses as passed. */
  #allowedErrorStatus = false;

  constructor(api: Api, collections: CollectionsState, tabs: TabsState) {
    this.#api = api;
    this.#collections = collections;
    this.#tabs = tabs;
  }

  /** The environments to choose from. */
  get environments(): EnvironmentDraft[] {
    return this.shown ? (this.#collections.find(this.shown.collectionId)?.environments ?? []) : [];
  }

  /** Results that passed and failed so far. */
  get counts(): { passed: number; failed: number } {
    const passedCount = this.entries.filter((entry) => this.passed(entry)).length;
    return { passed: passedCount, failed: this.entries.length - passedCount };
  }

  /** The results come from more than one iteration. */
  get iterated(): boolean {
    return this.entries.some((entry) => entry.result.iteration > 1);
  }

  passed(entry: RunEntry): boolean {
    return passed(entry.result, this.#allowedErrorStatus);
  }

  /**
   * Opens the dialog for `target` with the collection's chosen environment;
   * for the target of the last run its settings and results stay.
   */
  open(target: RunTarget, environmentId: string | null): void {
    const same =
      this.#last?.collectionId === target.collectionId && this.#last.itemId === target.itemId;
    if (!same && this.running === null) {
      this.form = emptyForm(environmentId);
      this.entries = [];
      this.finished = false;
      this.stopped = null;
      this.#last = null;
    }
    this.error = null;
    this.shown = same || this.running === null ? target : this.#last;
  }

  /** Hides the dialog; a run goes on. */
  close(): void {
    this.shown = null;
    this.error = null;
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
    this.error = null;
    try {
      const ack = await this.#api.execute({
        type: 'startCollectionRun',
        collectionId: target.collectionId,
        settings,
      });
      if (ack.type !== 'collectionRunStarted') throw new Error(`unexpected answer ${ack.type}`);
      this.#last = target;
      this.#allowedErrorStatus = settings.allowErrorStatus ?? false;
      this.running = ack.collectionRunId;
      this.total = ack.total;
      this.entries = [];
      this.stopped = null;
      this.finished = false;
    } catch (error) {
      this.error = toUserText(error);
    }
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
      this.entries.push({
        runId: event.runId,
        requestId: event.requestId,
        result: event.result,
        outcome: event.outcome,
      });
    } else if (event.type === 'collectionRunFinished' && event.collectionRunId === this.running) {
      this.running = null;
      this.finished = true;
      this.stopped = event.stopped ?? null;
    }
  }

  /** Opens the result's request in a tab with this response; the dialog hides. */
  async openEntry(entry: RunEntry): Promise<void> {
    const target = this.#last;
    if (!target) return;
    try {
      await this.#tabs.openSaved(target.collectionId, entry.requestId);
      const tab = this.#tabs.active;
      if (tab) {
        tab.outcome = entry.outcome;
        tab.outcomeRun = entry.runId;
      }
      this.close();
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
      environmentId: this.form.environmentId,
      iterations,
      dataFile: this.form.dataFile,
      delayMs: delayMs ?? 0,
      stopOnFailure: this.form.stopOnFailure,
      allowErrorStatus: this.form.allowErrorStatus,
    };
  }
}
