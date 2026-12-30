// Comparing roles: the backend sends the same requests with several
// environments, each starting from nothing (no cookies or script variables of
// another role). The table shows where the roles get different answers. The
// statuses can be recorded; later comparisons and `clidog access` then show
// what changed.

import type { Api } from '../api';
import { toUserText } from '../errors';
import type {
  AppEvent,
  ExpectedAccessView,
  ExpectedStatusView,
  RunOutcome,
  RunResult,
  RunStop,
  TreeItemView,
  UserText,
} from '../types';
import type { CollectionsState } from './collections.svelte';
import type { EnvironmentChoice } from './environments.svelte';
import type { RunTarget } from './runner.svelte';
import { wholeNumber } from './runner.svelte';
import type { TabsState } from './tabs.svelte';

export interface ComparisonForm {
  /** The environments to send with, one per role. */
  environmentIds: string[];
  /** The request or folder to send first with every role; empty: none. */
  beforeId: string;
  readOnly: boolean;
  delayMs: string;
}

/** One request sent as one role. */
export interface ComparisonEntry {
  runId: number;
  requestId: string;
  environmentId: string;
  /** Sent first, e.g. a login. */
  before: boolean;
  result: RunResult;
  outcome: RunOutcome;
}

/** A request with the answers its roles got. */
export interface ComparisonRow {
  requestId: string;
  method: string;
  path: string[];
  before: boolean;
  /** By environment. */
  cells: Map<string, ComparisonEntry>;
}

/** Whether a result is as expected; `null` if nothing is expected. */
export type Verdict = boolean | null;

const FIRST_STATUS = 100;
const LAST_STATUS = 599;

function emptyForm(): ComparisonForm {
  return { environmentIds: [], beforeId: '', readOnly: true, delayMs: '0' };
}

/** The status of a result, `null` without a response. */
export function statusOf({ result: { outcome } }: ComparisonEntry): number | null {
  return outcome.kind === 'response' ? outcome.status : null;
}

/** Folders and requests in tree order, with their paths of names. */
export function flatItems(
  items: readonly TreeItemView[],
  around: readonly string[] = [],
): { id: string; path: string }[] {
  return items.flatMap((item) => {
    const names = [...around, item.name];
    const inner = item.kind === 'folder' ? flatItems(item.items, names) : [];
    return [{ id: item.id, path: names.join(' / ') }, ...inner];
  });
}

export class ComparisonState {
  shown = $state<RunTarget | null>(null);
  form = $state<ComparisonForm>(emptyForm());
  running = $state<number | null>(null);
  total = $state(0);
  entries = $state<ComparisonEntry[]>([]);
  /** The environments of the last comparison, in the order of its columns. */
  columns = $state<string[]>([]);
  selectedRun = $state<number | null>(null);
  finished = $state(false);
  stopped = $state<RunStop | null>(null);
  error = $state<UserText | null>(null);
  /** Leave out requests whose roles all got the same, expected answer. */
  onlyNotable = $state(false);
  #expected = $state<ExpectedAccessView>({ beforeId: null, statuses: [] });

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

  get selected(): ComparisonEntry | undefined {
    return this.entries.find((entry) => entry.runId === this.selectedRun);
  }

  /** A row per request, in the order they were sent. */
  get rows(): ComparisonRow[] {
    // Built anew for each reader, never changed afterwards.
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    const rows = new Map<string, ComparisonRow>();
    for (const entry of this.entries) {
      const { requestId, before, result } = entry;
      let row = rows.get(requestId);
      if (!row) {
        const { method, path } = result;
        // eslint-disable-next-line svelte/prefer-svelte-reactivity
        row = { requestId, method, path, before, cells: new Map() };
        rows.set(requestId, row);
      }
      row.cells.set(entry.environmentId, entry);
    }
    const all = [...rows.values()];
    return this.onlyNotable ? all.filter((row) => this.differs(row) || this.#unexpected(row)) : all;
  }

  /** Whether the roles got different statuses. */
  differs(row: ComparisonRow): boolean {
    const [first, ...others] = [...row.cells.values()].map(statusOf);
    return others.some((status) => status !== first);
  }

  #unexpected(row: ComparisonRow): boolean {
    return [...row.cells.values()].some((entry) => this.verdict(entry) === false);
  }

  /** The status expected of a request with an environment. */
  expected({ requestId, environmentId }: ComparisonEntry): number | null {
    const found = this.#expected.statuses.find(
      (known) => known.requestId === requestId && known.environmentId === environmentId,
    );
    return found?.status ?? null;
  }

  verdict(entry: ComparisonEntry): Verdict {
    const expected = this.expected(entry);
    return expected === null || entry.before ? null : statusOf(entry) === expected;
  }

  /** How many results differ from what is expected. */
  get unexpected(): number {
    return this.entries.filter((entry) => this.verdict(entry) === false).length;
  }

  /** There are results that can be recorded. */
  get recordable(): boolean {
    return this.running === null && this.#recordable().length > 0;
  }

  #recordable(): ComparisonEntry[] {
    return this.entries.filter((entry) => !entry.before && statusOf(entry) !== null);
  }

  /** Shows `target`; the last comparison's own stays, a running one too. */
  async open(target: RunTarget): Promise<void> {
    this.error = null;
    const shown = this.shown;
    const same = shown?.collectionId === target.collectionId && shown.itemId === target.itemId;
    if (same || this.running !== null) return;
    this.form = emptyForm();
    this.entries = [];
    this.columns = [];
    this.selectedRun = null;
    this.finished = false;
    this.stopped = null;
    this.#expected = { beforeId: null, statuses: [] };
    this.shown = target;
    try {
      const { collectionId } = target;
      const result = await this.#api.query({ type: 'expectedAccess', collectionId });
      if (result.type !== 'expectedAccess') throw new Error(`unexpected answer ${result.type}`);
      if (this.shown?.collectionId !== collectionId) return;
      this.#expected = result.access;
      this.form.beforeId = result.access.beforeId ?? '';
      this.form.environmentIds = this.#likelyRoles(collectionId);
    } catch (error) {
      this.error = toUserText(error);
    }
  }

  /** The recorded roles, else those of the chosen stage. */
  #likelyRoles(collectionId: string): string[] {
    const collection = this.#collections.find(collectionId);
    const environments = collection?.environments ?? [];
    const recorded = this.#expected.statuses.map((known) => known.environmentId);
    if (recorded.length > 0) {
      return environments.map(({ id }) => id).filter((id) => recorded.includes(id));
    }
    const chosen = this.#environments.of(collection);
    const stage = chosen?.parentId ?? chosen?.id;
    if (!stage) return [];
    return environments.filter(({ parentId }) => parentId === stage).map(({ id }) => id);
  }

  /** Adds or removes an environment. */
  toggle(environmentId: string): void {
    const ids = this.form.environmentIds;
    this.form.environmentIds = ids.includes(environmentId)
      ? ids.filter((id) => id !== environmentId)
      : [...ids, environmentId];
  }

  async start(): Promise<void> {
    const target = this.shown;
    if (!target || this.running !== null) return;
    this.error = null;
    const delayMs = wholeNumber(this.form.delayMs);
    if (delayMs === undefined) {
      this.error = { key: 'runner.invalid_delay', args: {} };
      return;
    }
    // Columns in the order of the environments, however they were chosen.
    const known = this.#collections.find(target.collectionId)?.environments ?? [];
    const environmentIds = known
      .map(({ id }) => id)
      .filter((id) => this.form.environmentIds.includes(id));
    if (environmentIds.length === 0) {
      this.error = { key: 'comparison.no_roles', args: {} };
      return;
    }
    try {
      const ack = await this.#api.execute({
        type: 'startComparison',
        collectionId: target.collectionId,
        settings: {
          itemId: target.itemId,
          environmentIds,
          beforeId: this.form.beforeId || null,
          readOnly: this.form.readOnly,
          delayMs: delayMs ?? 0,
        },
      });
      if (ack.type !== 'collectionRunStarted') throw new Error(`unexpected answer ${ack.type}`);
      this.running = ack.collectionRunId;
      this.total = ack.total;
      this.columns = environmentIds;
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
    if (event.type === 'comparisonProgress' && event.collectionRunId === this.running) {
      const { runId, requestId, environmentId, before, result, outcome } = event;
      this.entries.push({ runId, requestId, environmentId, before, result, outcome });
    } else if (event.type === 'collectionRunFinished' && event.collectionRunId === this.running) {
      this.running = null;
      this.finished = true;
      this.stopped = event.stopped ?? null;
    }
  }

  /** Records every status of the comparison as expected. */
  async record(): Promise<void> {
    await this.#expect(
      this.#recordable().map((entry) => ({
        requestId: entry.requestId,
        environmentId: entry.environmentId,
        status: statusOf(entry),
      })),
    );
  }

  /** Expects this status of one result's role (empty: nothing any more). */
  async expect(entry: ComparisonEntry, text: string): Promise<void> {
    const status = wholeNumber(text);
    if (status === undefined || (status !== null && !isStatus(status))) {
      this.error = { key: 'comparison.invalid_status', args: {} };
      return;
    }
    const { requestId, environmentId } = entry;
    await this.#expect([{ requestId, environmentId, status }]);
  }

  async #expect(statuses: ExpectedStatusView[]): Promise<void> {
    if (!this.shown) return;
    this.error = null;
    try {
      const ack = await this.#api.execute({
        type: 'expectAccess',
        collectionId: this.shown.collectionId,
        beforeId: this.form.beforeId || null,
        statuses,
      });
      if (ack.type !== 'accessExpected') throw new Error(`unexpected answer ${ack.type}`);
      this.#expected = ack.access;
    } catch (error) {
      this.error = toUserText(error);
    }
  }

  /** Opens the result's request in a tab with this response. */
  async openEntry(entry: ComparisonEntry): Promise<void> {
    if (!this.shown) return;
    try {
      await this.#tabs.openWithOutcome(this.shown.collectionId, entry);
    } catch (error) {
      this.error = toUserText(error);
    }
  }
}

function isStatus(status: number): boolean {
  return status >= FIRST_STATUS && status <= LAST_STATUS;
}
