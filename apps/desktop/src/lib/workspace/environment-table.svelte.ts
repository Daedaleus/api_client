// The variables of a collection and its environments side by side: what is
// edited but not saved, which values are missing, and who can read the
// secrets. Edits are kept apart from the collection, so a reload from disk
// or a look at another area loses none of them.

import type { Api } from '../api';
import { environmentColor, environmentLayers, environmentTree } from '../environment-tree';
import { toUserText } from '../errors';
import type {
  CollectionView,
  EnvironmentColor,
  EnvironmentDraft,
  RecipientsView,
  UserText,
  VariableDraft,
  VariableUseView,
} from '../types';
import { SECRET_MASK } from '../variables';
import type { CollectionsState } from './collections.svelte';
import type { Navigation } from './navigation.svelte';
import type { RequestTab } from './request-tab.svelte';
import { foldersAround } from './tree';

/** The column of the collection's own variables; the others have an environment's id. */
export const COLLECTION_COLUMN = 'collection';

export interface Column {
  id: string;
  /** The environment's full name. */
  name: string;
  color: EnvironmentColor | null;
  readOnly: boolean;
}

/** What a cell without a value of its own means. */
export type CellState = 'set' | 'off' | 'inherited' | 'missing' | 'empty';

export interface Cell {
  state: CellState;
  value: string;
  secret: boolean;
  /** A secret that is stored: its value is not known here, only that there is one. */
  stored: boolean;
}

/** A variable that requests need and that some environments lack. */
export interface MissingVariable {
  name: string;
  /** The columns' names. */
  where: string[];
  requestIds: string[];
}

/** One place a variable can be defined in, weakest first. */
export interface Step {
  kind: 'collection' | 'environment' | 'folder' | 'request';
  /** The environment's or folder's name. */
  name: string;
  /** Its value there (secrets masked), `null` if not set. */
  value: string | null;
}

/** A changed value; `null`: no value there any more. */
type Edit = { value: string; secret: boolean } | null;

interface Edits {
  /** By column and variable name. */
  cells: Record<string, Record<string, Edit>>;
  /** New variables, in the order they were added. */
  added: string[];
}

export class EnvironmentTable {
  saving = $state(false);
  error = $state<UserText | null>(null);
  /** The variable whose origin is explained. */
  explained = $state<string | null>(null);
  recipients = $state<RecipientsView | null>(null);

  #uses = $state<VariableUseView[]>([]);
  /** Unsaved changes by collection id. */
  #edits = $state<Record<string, Edits>>({});
  /** The latest call of `load`; answers to earlier ones are outdated. */
  #loading = 0;
  /** The collection of the last `load`. */
  #loaded: string | null = null;
  readonly #api: Api;
  readonly #collections: CollectionsState;
  readonly #navigation: Navigation;

  constructor(api: Api, collections: CollectionsState, navigation: Navigation) {
    this.#api = api;
    this.#collections = collections;
    this.#navigation = navigation;
  }

  get collection(): CollectionView | undefined {
    return this.#navigation.current;
  }

  /** Reads what the requests need and who can read the secrets. */
  async load(): Promise<void> {
    const collectionId = this.collection?.id;
    if (!collectionId) return;
    const loading = ++this.#loading;
    if (this.#loaded !== collectionId) this.error = null;
    this.#loaded = collectionId;
    try {
      const [uses, recipients] = await Promise.all([
        this.#api.query({ type: 'variableUses', collectionId }),
        this.#api.query({ type: 'recipients', collectionId }),
      ]);
      if (loading !== this.#loading) return;
      if (uses.type !== 'variableUses') throw new Error(`unexpected answer ${uses.type}`);
      if (recipients.type !== 'recipients') {
        throw new Error(`unexpected answer ${recipients.type}`);
      }
      this.#uses = uses.uses;
      this.recipients = recipients.recipients;
    } catch (error) {
      if (loading === this.#loading) this.error = toUserText(error);
    }
  }

  get columns(): Column[] {
    const { collection } = this;
    if (!collection) return [];
    const own: Column = { id: COLLECTION_COLUMN, name: '', color: null, readOnly: false };
    const { environments } = collection;
    const columns = environmentTree(environments).map(({ environment, path }) => ({
      id: environment.id,
      name: path,
      color: environmentColor(environments, environment.id),
      readOnly: environment.readOnly ?? false,
    }));
    return [own, ...columns];
  }

  /** The variables' names: defined ones, new ones, and those only requests mention. */
  get names(): string[] {
    const names: string[] = [];
    const add = (name: string) => {
      if (name !== '' && !names.includes(name)) names.push(name);
    };
    for (const { id } of this.columns) {
      for (const variable of this.#stored(id)) {
        const name = variable.name.trim();
        if (this.#edit(id, name) !== null) add(name);
      }
    }
    this.#current?.added.forEach(add);
    this.#uses.forEach(({ name }) => add(name));
    return names;
  }

  cell(column: string, name: string): Cell {
    const variable = this.#variable(column, name);
    if (variable) {
      const stored = variable.secret && this.#edit(column, name) === undefined;
      return {
        state: variable.enabled ? 'set' : 'off',
        value: variable.value,
        secret: variable.secret,
        stored,
      };
    }
    let state: CellState = 'empty';
    if (this.#lacks(column, name)) state = 'missing';
    else if (this.#sources(column).some((id) => id !== column && this.#usable(id, name))) {
      state = 'inherited';
    }
    return { state, value: '', secret: false, stored: false };
  }

  get missing(): MissingVariable[] {
    return this.#uses.flatMap(({ name, requestIds }) => {
      const where = this.columns.filter(({ id }) => this.#lacks(id, name));
      return where.length > 0
        ? [{ name, where: where.map((column) => column.name), requestIds }]
        : [];
    });
  }

  get dirty(): boolean {
    return this.#current !== undefined;
  }

  /** Sets a value; an empty one removes it, for a stored secret it means "keep". */
  set(column: string, name: string, value: string): void {
    const stored = this.#storedVariable(column, name);
    if (value !== '') {
      const secret = this.#variable(column, name)?.secret ?? this.#secretElsewhere(name);
      this.#change(column, name, { value, secret });
    } else if (!stored || stored.secret) {
      this.#change(column, name, undefined);
    } else {
      this.#change(column, name, null);
    }
  }

  /** Whether a value can be made a secret or a plain one: a stored secret would lose its value. */
  canToggleSecret(column: string, name: string): boolean {
    const cell = this.cell(column, name);
    return cell.state === 'set' && !cell.stored;
  }

  toggleSecret(column: string, name: string): void {
    const variable = this.#variable(column, name);
    if (!variable || !this.canToggleSecret(column, name)) return;
    this.#change(column, name, { value: variable.value, secret: !variable.secret });
  }

  /** Adds a row (or finds the one there is). */
  add(name: string): void {
    const trimmed = name.trim();
    const { collection } = this;
    if (!collection || trimmed === '') return;
    if (!this.names.includes(trimmed)) this.#editsOf(collection.id).added.push(trimmed);
    this.explained = trimmed;
  }

  /** Removes a variable from the collection and every environment that can be written. */
  remove(name: string): void {
    const { collection } = this;
    if (!collection) return;
    for (const { id, readOnly } of this.columns) {
      if (!readOnly) this.#change(id, name, this.#storedVariable(id, name) ? null : undefined);
    }
    const edits = this.#current;
    if (edits) edits.added = edits.added.filter((added) => added !== name);
    this.#dropIfEmpty(collection.id);
  }

  /** The collections with changes that are not saved. */
  get unsaved(): string[] {
    return Object.keys(this.#edits);
  }

  discard(): void {
    if (this.collection) delete this.#edits[this.collection.id];
    this.error = null;
  }

  /** Saves every changed column; what fails stays as an edit. */
  async save(): Promise<void> {
    const collectionId = this.collection?.id;
    if (!collectionId || this.saving || !this.dirty) return;
    this.saving = true;
    this.error = null;
    try {
      for (const column of Object.keys(this.#edits[collectionId]?.cells ?? {})) {
        const collection = this.#collections.find(collectionId);
        const command = collection && this.#saveCommand(collection, column);
        if (command && !(await this.#collections.run(command))) {
          this.error = this.#collections.error;
          return;
        }
        delete this.#edits[collectionId]?.cells[column];
      }
      delete this.#edits[collectionId];
    } finally {
      this.saving = false;
    }
  }

  /**
   * Where `name` can get its value for the request of `tab`, weakest first;
   * without a request of this collection only collection and environments
   * (the chosen one after those it belongs to).
   */
  origin(name: string, environments: EnvironmentDraft[], tab: RequestTab | null): Step[] {
    const { collection } = this;
    if (!collection) return [];
    const shown = (variable: VariableDraft | undefined) => {
      if (!variable?.enabled) return null;
      return variable.secret ? SECRET_MASK : variable.value;
    };
    const steps: Step[] = [
      { kind: 'collection', name: '', value: shown(this.#variable(COLLECTION_COLUMN, name)) },
    ];
    for (const environment of environments) {
      const value = shown(this.#variable(environment.id, name));
      steps.push({ kind: 'environment', name: environment.name, value });
    }
    if (tab?.saved?.collectionId === collection.id) {
      for (const folder of foldersAround(collection, tab.saved.requestId)) {
        const value = shown(lastOf(folder.variables, name));
        steps.push({ kind: 'folder', name: folder.name, value });
      }
      steps.push({ kind: 'request', name: '', value: shown(lastOf(tab.draft.variables, name)) });
    }
    return steps;
  }

  /** The columns whose variables apply in `column`, itself included. */
  #sources(column: string): string[] {
    const layers = environmentLayers(this.collection?.environments ?? [], column);
    return [COLLECTION_COLUMN, ...layers.map(({ id }) => id)];
  }

  /** Requests need `name`, and `column` neither has it nor takes it over. */
  #lacks(column: string, name: string): boolean {
    if (!this.#uses.some((use) => use.name === name)) return false;
    if (this.#sources(column).some((id) => this.#usable(id, name))) return false;
    // What passes its variables on need not have it: those below can.
    const environments = this.collection?.environments ?? [];
    return column === COLLECTION_COLUMN
      ? environments.length === 0
      : environments.every(({ parentId }) => parentId !== column);
  }

  #usable(column: string, name: string): boolean {
    return this.#variable(column, name)?.enabled === true;
  }

  /** What is a secret in one place is one in the others. */
  #secretElsewhere(name: string): boolean {
    return this.columns.some(({ id }) => this.#variable(id, name)?.secret === true);
  }

  /** The variable as edited. */
  #variable(column: string, name: string): VariableDraft | undefined {
    const edit = this.#edit(column, name);
    if (edit === null) return undefined;
    return edit ? { name, enabled: true, ...edit } : this.#storedVariable(column, name);
  }

  #storedVariable(column: string, name: string): VariableDraft | undefined {
    return lastOf(this.#stored(column), name);
  }

  #stored(column: string): VariableDraft[] {
    const { collection } = this;
    if (column === COLLECTION_COLUMN) return collection?.variables ?? [];
    return collection?.environments.find(({ id }) => id === column)?.variables ?? [];
  }

  get #current(): Edits | undefined {
    return this.collection && this.#edits[this.collection.id];
  }

  #edit(column: string, name: string): Edit | undefined {
    const cells = this.#current?.cells[column];
    // A variable may be called like something every object has.
    return cells && Object.hasOwn(cells, name) ? cells[name] : undefined;
  }

  #editsOf(collectionId: string): Edits {
    this.#edits[collectionId] ??= { cells: {}, added: [] };
    return this.#edits[collectionId];
  }

  /** Notes a change; `undefined` or what is stored anyway takes it back. */
  #change(column: string, name: string, edit: Edit | undefined): void {
    const { collection } = this;
    if (!collection) return;
    const stored = this.#storedVariable(column, name);
    const same =
      edit && stored?.enabled && edit.value === stored.value && edit.secret === stored.secret;
    const { cells } = this.#editsOf(collection.id);
    if (edit === undefined || same) {
      delete cells[column]?.[name];
      if (Object.keys(cells[column] ?? {}).length === 0) delete cells[column];
    } else {
      (cells[column] ??= {})[name] = edit;
    }
    this.#dropIfEmpty(collection.id);
  }

  #dropIfEmpty(collectionId: string): void {
    const edits = this.#edits[collectionId];
    if (edits && edits.added.length === 0 && Object.keys(edits.cells).length === 0) {
      delete this.#edits[collectionId];
    }
  }

  #saveCommand(collection: CollectionView, column: string) {
    const edits = this.#edits[collection.id]?.cells[column] ?? {};
    const collectionId = collection.id;
    if (column === COLLECTION_COLUMN) {
      const { auth, certificateCheck, transport, scripts, docs } = $state.snapshot(collection);
      return {
        type: 'saveDefaults' as const,
        collectionId,
        itemId: collectionId,
        variables: withEdits($state.snapshot(collection.variables), edits),
        auth,
        certificateCheck,
        transport,
        scripts,
        docs,
      };
    }
    const environment = collection.environments.find(({ id }) => id === column);
    // Deleted meanwhile: nothing left to save.
    if (!environment) return undefined;
    const draft = $state.snapshot(environment);
    return {
      type: 'saveEnvironment' as const,
      collectionId,
      environment: { ...draft, variables: withEdits(draft.variables, edits) },
    };
  }
}

/** The row that counts for `name`: the last enabled one, else the last. */
function lastOf(variables: readonly VariableDraft[], name: string): VariableDraft | undefined {
  const rows = variables.filter((variable) => variable.name.trim() === name);
  return rows.filter((variable) => variable.enabled).at(-1) ?? rows.at(-1);
}

/** `variables` with the edits applied in place; new ones go to the end. */
function withEdits(variables: VariableDraft[], edits: Record<string, Edit>): VariableDraft[] {
  let rows = variables;
  for (const [name, edit] of Object.entries(edits)) {
    if (edit === null) {
      rows = rows.filter((row) => row.name.trim() !== name);
      continue;
    }
    const changed = { name, enabled: true, value: edit.value, secret: edit.secret };
    const old = lastOf(rows, name);
    rows = old ? rows.map((row) => (row === old ? changed : row)) : [...rows, changed];
  }
  return rows;
}
