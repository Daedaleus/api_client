// The workspace: open collections, editor tabs and the questions to the
// user, plus the actions that involve more than one of them (deleting a
// request also closes its tab, creating one opens it, …).

import type { Api } from '../api';
import { environmentPath } from '../environment-tree';
import { toUserText } from '../errors';
import { i18n } from '../i18n/i18n.svelte';
import { readJson, writeJson, type KeyValueStorage } from '../storage';
import type {
  CertificateCheckView,
  CollectionView,
  CommandAck,
  EnvironmentDraft,
  ExportFormat,
  SendContext,
  SnippetLanguage,
  TreeItemView,
  VariableDraft,
} from '../types';
import { apiAssist, type ScriptAssist } from '../script-assist';
import { scopeInfo, scopeValues, type VariableInfo, type VariableLayer } from '../variables';
import { withBuiltIn } from '../variable-text';
import type { DefaultsTab } from './defaults-tab.svelte';
import type { Comparable } from '../compare';
import { formatClock } from '../format';
import { CollectionsState } from './collections.svelte';
import { Dialogs } from './dialogs.svelte';
import { CookiesState } from './cookies.svelte';
import { EnvironmentChoice } from './environments.svelte';
import { EnvironmentTable } from './environment-table.svelte';
import { ExamplesState } from './examples.svelte';
import { exportOptions, responseOptions } from './export-target';
import {
  type ImportFormat,
  isFolder,
  sourceFile,
  sourceOptions,
  targetOptions,
} from './import-source';
import { withLogin } from './login';
import { ProjectsState, isInside } from './projects.svelte';
import { KeysState } from './keys.svelte';
import { RecipientsState } from './recipients.svelte';
import { ComparisonState } from './comparison.svelte';
import { type RunMode, RunnerState, type RunTarget } from './runner.svelte';
import { SourceUpdate } from './source-update.svelte';
import type { RequestTab } from './request-tab.svelte';
import { type AnyTab, TabsState } from './tabs.svelte';
import { baseName, dropPlace, foldersAround, locate, moveTargets } from './tree';
import { TreeDrag } from './drag.svelte';
import { isSession, sessionOf } from './session';
import { Folding } from './folding.svelte';
import { Layout } from '../layout.svelte';
import { FlowsState } from './flows.svelte';
import { GrpcMethodsState } from './grpc-methods.svelte';
import { HistoryState } from './history.svelte';
import { type Area, Navigation } from './navigation.svelte';
import { SettingsState } from './settings.svelte';
import { TriesState } from './tries.svelte';
import { VersionCheck } from './version-check.svelte';
import { isGrpcUrl, isHubUrl, isSocketUrl } from './socket.svelte';
import { CurlState } from './curl.svelte';
import { SignalRState } from './signalr.svelte';
import { DefaultsState } from './defaults.svelte';

/** An environment open in the editor: a copy, so cancelling changes nothing. */
export interface EnvironmentEdit {
  collectionId: string;
  draft: EnvironmentDraft;
}

/** Storage key of the open tabs (see `session.ts`). */
const SESSION_KEY = 'openTabs';

export class Workspace {
  readonly collections: CollectionsState;
  readonly tabs: TabsState;
  /** Collections that belong together. */
  readonly projects: ProjectsState;
  /** The area and the collection the user is in. */
  readonly navigation: Navigation;
  readonly dialogs = new Dialogs();
  readonly environments: EnvironmentChoice;
  /** The variables of all environments side by side. */
  readonly environmentTable: EnvironmentTable;
  /** Who secrets are encrypted for (dialog). */
  readonly recipients: RecipientsState;
  /** The user's own keys for secrets. */
  readonly keys: KeysState;
  readonly cookies: CookiesState;
  readonly grpcMethods: GrpcMethodsState;
  /** Variables and authentication of a collection or folder (dialog). */
  readonly defaults: DefaultsState;
  /** cURL export and import. */
  readonly curl: CurlState;
  /** Reading captured SignalR messages (dialog). */
  readonly signalr: SignalRState;
  readonly examples: ExamplesState;
  /** Running a collection or folder (dialog). */
  readonly runner: RunnerState;
  readonly comparison: ComparisonState;
  /** Trying values at a place of a request. */
  readonly tries: TriesState;
  /** What the runs area shows. */
  runMode = $state<RunMode>('run');
  /** An update of a collection from its source, to look at first. */
  readonly sourceUpdate: SourceUpdate;
  /** Tests over several requests (dialog). */
  readonly flows: FlowsState;
  /** Checker and completion of the script editor. */
  readonly scriptAssist: ScriptAssist;
  /** The same for flows, which have their own API. */
  readonly flowAssist: ScriptAssist;
  /** Sizes of the areas of the window. */
  readonly layout: Layout;
  /** Collections folded in the sidebar tree. */
  readonly folding: Folding;
  /** Dragging items in the sidebar tree. */
  readonly drag = new TreeDrag();
  /** Requests sent before (sidebar). */
  readonly history: HistoryState;
  /** The app's own settings (dialog). */
  readonly settings: SettingsState;
  /** This version and whether there is a newer one. */
  readonly version: VersionCheck;
  /** The quick search (Ctrl+K) is open. */
  searching = $state(false);
  /** The filter above the sidebar tree. */
  treeFilter = $state('');
  /** The environment being edited, if the editor is open. */
  editing = $state<EnvironmentEdit | null>(null);
  readonly #api: Api;
  readonly #storage: KeyValueStorage | null;
  /** The last session's tabs are back: from now on the open tabs are remembered. */
  restored = $state(false);
  /** The user is asked whether to quit. */
  #quitting = false;
  /** Collections are being read again. */
  #reloading = false;
  /** Asked for (again) since the last pass began. */
  #reloadWanted = false;

  constructor(api: Api, storage: KeyValueStorage | null) {
    this.scriptAssist = apiAssist(api, 'request', () => ({
      requests: [],
      variables: this.#scriptVariables(),
      xml: this.#xmlResponses(),
    }));
    this.flowAssist = apiAssist(api, 'flow', () => this.flows.scriptNames);
    this.#api = api;
    this.#storage = storage;
    this.layout = new Layout(storage);
    this.folding = new Folding(storage);
    this.collections = new CollectionsState(api, storage);
    this.tabs = new TabsState(api);
    this.projects = new ProjectsState(api, storage, this.collections);
    this.navigation = new Navigation(this.collections, this.projects, this.tabs);
    this.tabs.onopened = () => {
      if (this.navigation.besideRequests) this.go('requests');
    };
    this.environments = new EnvironmentChoice(storage);
    this.environmentTable = new EnvironmentTable(api, this.collections, this.navigation);
    this.recipients = new RecipientsState(api, this.collections);
    this.keys = new KeysState(api, this.dialogs);
    this.keys.onchanged = () => void this.recipients.refreshKeys();
    this.cookies = new CookiesState(api, this.dialogs);
    this.grpcMethods = new GrpcMethodsState(api);
    this.defaults = new DefaultsState(api, this.collections, this.tabs);
    this.collections.onapplied = (collection) => this.defaults.refresh(collection);
    this.curl = new CurlState(api, this.tabs);
    this.signalr = new SignalRState(api);
    this.examples = new ExamplesState(api, this.dialogs);
    this.history = new HistoryState(api, this.tabs, this.dialogs);
    this.settings = new SettingsState(api);
    this.version = new VersionCheck(api, storage);
    this.runner = new RunnerState(api, this.collections, this.tabs, this.environments);
    this.comparison = new ComparisonState(api, this.collections, this.tabs, this.environments);
    this.tries = new TriesState(api, this.collections, this.tabs, this.environments);
    this.sourceUpdate = new SourceUpdate({
      api,
      dialogs: this.dialogs,
      collections: this.collections,
      refreshTabs: (collectionId) => this.tabs.refresh(collectionId),
      onshow: () => this.go('update'),
      onclose: () => this.go('requests'),
    });
    this.flows = new FlowsState({
      api,
      collections: this.collections,
      tabs: this.tabs,
      dialogs: this.dialogs,
      environments: this.environments,
      storage,
    });
  }

  /** The collection a tab's request belongs to (none for scratch tabs). */
  collectionOf(tab: RequestTab): CollectionView | undefined {
    return tab.saved ? this.collections.find(tab.saved.collectionId) : undefined;
  }

  /** Shows an area of the rail. */
  go(area: Area): void {
    this.navigation.area = area;
    void this.history.show(area === 'history');
  }

  /** Shows the cookies a tab's request is sent with. */
  openCookies(tab: RequestTab): Promise<void> {
    const collection = this.collectionOf(tab);
    return this.cookies.open(
      collection?.id ?? null,
      collection?.name ?? i18n.t('cookies.no_collection'),
    );
  }

  /** Shows the runs of a collection or folder. */
  openRunner(collectionId: string, itemId: string, name: string): void {
    this.navigation.choose(collectionId);
    this.runner.open({ collectionId, itemId, name });
    this.runMode = 'run';
    this.go('runs');
  }

  /** Shows the comparison of roles for a collection or folder. */
  async openComparison(collectionId: string, itemId: string, name: string): Promise<void> {
    this.navigation.choose(collectionId);
    this.runMode = 'compare';
    this.go('runs');
    await this.comparison.open({ collectionId, itemId, name });
  }

  /** Shows trying values for a request, or to choose one of a collection. */
  async openTries(collectionId: string, itemId: string, name: string): Promise<void> {
    this.navigation.choose(collectionId);
    this.runMode = 'try';
    this.go('runs');
    await this.tries.open({ collectionId, itemId, name });
  }

  /** The state behind what the runs area shows. */
  get #runs(): RunnerState | ComparisonState | TriesState {
    return { run: this.runner, compare: this.comparison, try: this.tries }[this.runMode];
  }

  /** What the runs area is about. */
  get #runTarget(): RunTarget | null {
    return this.#runs.shown;
  }

  /** Starts what the runs area is set to. */
  startRun(): Promise<void> {
    return this.#runs.start();
  }

  /** Switches what the runs area does. */
  async chooseRunMode(mode: RunMode): Promise<void> {
    const target = this.#runTarget;
    if (target && mode !== this.runMode) await this.#openRuns(mode, target);
  }

  async #openRuns(mode: RunMode, { collectionId, itemId, name }: RunTarget): Promise<void> {
    if (mode === 'compare') await this.openComparison(collectionId, itemId, name);
    else if (mode === 'try') await this.openTries(collectionId, itemId, name);
    else this.openRunner(collectionId, itemId, name);
  }

  /** Shows the flows of a collection. */
  async openFlows(collectionId: string): Promise<void> {
    this.navigation.choose(collectionId);
    this.go('flows');
    await this.flows.open(collectionId);
  }

  /** Shows the area of flows or runs: as it was left, unless another collection is chosen. */
  async showArea(area: 'flows' | 'runs'): Promise<void> {
    const { chosen, current } = this.navigation;
    const last = area === 'flows' ? this.flows.shown : (this.#runTarget?.collectionId ?? null);
    const open = this.navigation.find(chosen ?? last) ?? current;
    if (!open) {
      // An empty project: there is nothing to run.
      this.go('requests');
      return;
    }
    if (area === 'flows') await this.openFlows(open.id);
    else if (last === open.id) this.go('runs');
    else {
      const target = { collectionId: open.id, itemId: open.id, name: open.name };
      await this.#openRuns(this.runMode, target);
    }
  }

  /** Shows the current area for another collection. */
  async chooseCollection(collectionId: string): Promise<void> {
    this.navigation.choose(collectionId);
    const { area } = this.navigation;
    if (area === 'flows' || area === 'runs') await this.showArea(area);
  }

  /** Chooses a project (`null`: none); flows and runs change with it. */
  async chooseProject(root: string | null): Promise<void> {
    if (root === null) this.projects.leave();
    else if (!(await this.projects.open(root))) return;
    this.#projectChosen();
  }

  #projectChosen(): void {
    this.navigation.choose(null);
    const { area } = this.navigation;
    if (area === 'flows' || area === 'runs') void this.showArea(area);
  }

  /** Lets the user pick the folder of a project. */
  async openProject(): Promise<void> {
    const path = await this.#api.pickFolder();
    if (path) await this.chooseProject(path);
  }

  /**
   * Creates a project in a folder the user picks: with `collection`, or with
   * the open collections in that folder.
   */
  async createProject(collection?: CollectionView): Promise<void> {
    const path = await this.#api.pickFolder(targetOptions());
    if (!path) return;
    const name = await this.dialogs.askName({ key: 'project.new', args: {} }, baseName(path));
    if (!name || !(await this.projects.create(path, name))) return;
    const members = collection
      ? [collection]
      : this.collections.collections.filter(
          ({ root, temporary }) => !temporary && isInside(root, path),
        );
    for (const { root } of members) {
      if (!(await this.projects.add(path, root))) break;
    }
    this.#projectChosen();
  }

  async renameProject(): Promise<void> {
    const before = this.projects.current?.name;
    if (before === undefined) return;
    const name = await this.dialogs.askName({ key: 'project.rename', args: {} }, before);
    if (name && name !== before) await this.projects.rename(name);
  }

  /**
   * Puts a collection into the chosen project. With `ask` the user decides
   * (the file is shared with others). What stays outside would be hidden, so
   * then all collections are shown again.
   */
  async #intoProject({ root }: CollectionView, ask: boolean): Promise<void> {
    const project = this.projects.current;
    if (!project || this.projects.lists(root)) return;
    const wanted =
      !project.readOnly &&
      (!ask ||
        (await this.dialogs.confirm(
          { key: 'project.add_title', args: { name: project.name } },
          { key: 'project.add_message', args: {} },
        )));
    if (wanted && (await this.projects.add(project.root, root))) return;
    this.projects.leave();
  }

  /** The collection whose environment applies to what is shown (none for an unsaved request). */
  get environmentCollection(): CollectionView | undefined {
    const { area, current } = this.navigation;
    if (area === 'flows') return this.collections.find(this.flows.shown ?? '');
    if (area === 'runs') return this.collections.find(this.#runTarget?.collectionId ?? '');
    if (area === 'environments') return current;
    const tab = this.tabs.active;
    return tab ? this.collectionOf(tab) : current;
  }

  /** Listens for run results and history changes; resolves to an unsubscribe function. */
  connect(): Promise<() => void> {
    return this.#api.onEvent((event) => {
      if (event.type === 'historyChanged') void this.history.changed(event.error);
      else if (event.type === 'cookiesNotKept') this.collections.error = event.error;
      else if (event.type === 'runFinished' || 'socketId' in event) this.tabs.handle(event);
      else {
        // Runs of requests and of flows; each takes only its own.
        this.runner.handle(event);
        this.comparison.handle(event);
        this.tries.handle(event);
        this.flows.handle(event);
      }
    });
  }

  /** Opens the collections and then the tabs of the last session. */
  async restore(): Promise<void> {
    await this.collections.restore();
    await this.projects.restore();
    // Settings that could not be applied at start are pointed out.
    const problem = await this.settings.startupProblem();
    if (problem) this.collections.error = problem;
    const session = readJson(this.#storage, SESSION_KEY, null, isSession);
    if (session) {
      await this.tabs.restore(
        session,
        (id) => this.collections.find(id) !== undefined,
        ({ collectionId, itemId, draft }) => {
          const page = this.defaults.create(collectionId, itemId);
          if (page && draft) page.draft = draft;
          return page;
        },
      );
    }
    this.restored = true;
  }

  /** Remembers the open tabs for the next start (once the last ones are back). */
  rememberTabs(): void {
    if (!this.restored) return;
    writeJson(this.#storage, SESSION_KEY, sessionOf(this.tabs.all, this.tabs.activeKey));
  }

  /** Lets the user pick a file (for bodies); its path or `null`. */
  pickFile(): Promise<string | null> {
    return this.#api.pickFile();
  }

  async openCollection(): Promise<void> {
    const path = await this.#api.pickFolder();
    if (path) await this.openFolder(path);
  }

  /** Opens the collection in a folder, or the project if there is no collection. */
  async openFolder(path: string): Promise<void> {
    const opened = await this.collections.run({ type: 'openCollection', path });
    if (opened) {
      await this.#intoProject(opened.collection, true);
      return;
    }
    const { error } = this.collections;
    if (error?.key !== 'error.not_a_collection') return;
    await this.chooseProject(path);
    if (this.collections.error?.key === 'error.not_a_project') this.collections.error = error;
  }

  /** Takes over what changed on disk in a collection and its open tabs. */
  async reloadCollection(collectionId: string): Promise<void> {
    await this.collections.reload(collectionId);
    await this.tabs.refresh(collectionId);
  }

  /** The same for every open collection (when the window gets the focus). */
  async reloadCollections(): Promise<void> {
    this.#reloadWanted = true;
    if (this.#reloading) return;
    this.#reloading = true;
    try {
      while (this.#reloadWanted) {
        this.#reloadWanted = false;
        await this.projects.reload();
        for (const { id } of [...this.collections.collections]) await this.reloadCollection(id);
      }
    } finally {
      this.#reloading = false;
    }
  }

  async createCollection(): Promise<void> {
    const path = await this.#api.pickFolder();
    if (!path) return;
    const name = await this.dialogs.askName(
      { key: 'dialog.new_collection', args: {} },
      baseName(path),
    );
    if (!name) return;
    const created = await this.collections.run({ type: 'createCollection', path, name });
    if (created) await this.#intoProject(created.collection, false);
  }

  /**
   * Imports another tool's collection: the user picks the file (for Bruno
   * the folder). The collection stays unsaved – in a temporary folder –
   * until "save as". What could not be taken over is shown afterwards.
   */
  async importCollection(format: ImportFormat): Promise<void> {
    const options = sourceOptions(format);
    const picked = isFolder(format)
      ? await this.#api.pickFolder(options)
      : await this.#api.pickFile(options);
    if (!picked) return;
    const file = sourceFile(format, picked);
    this.collections.error = null;
    try {
      await this.#finishImport(
        await this.#api.execute({ type: 'importCollection', file, path: null }),
      );
    } catch (error) {
      this.collections.error = toUserText(error);
    }
  }

  /**
   * Downloads a collection or description from a URL the user enters and
   * opens it unsaved; relative servers are resolved against the URL. If the
   * server asks for a login, the user is asked until it fits or they cancel.
   */
  async importFromUrl(): Promise<void> {
    const url = await this.dialogs.askText(
      { key: 'import.title_url', args: {} },
      { key: 'import.url_label', args: {} },
    );
    if (url) await this.importUrl(url);
  }

  /** The same for a URL that is known already. */
  async importUrl(url: string): Promise<void> {
    this.collections.error = null;
    try {
      const ack = await withLogin(this.dialogs, (login) => this.#api.importUrl(url, login));
      if (ack) await this.#finishImport(ack);
    } catch (error) {
      this.collections.error = toUserText(error);
    }
  }

  /** Updates a collection from a URL, keeping what the user changed. */
  async updateFromUrl(collectionId: string): Promise<void> {
    const collection = this.collections.find(collectionId);
    if (collection) await this.sourceUpdate.fromUrl(collection);
  }

  /** The same from a file. */
  async updateFromFile(collectionId: string): Promise<void> {
    const collection = this.collections.find(collectionId);
    if (collection) await this.sourceUpdate.fromFile(collection);
  }

  /** Opens an imported collection and lists what was left out. */
  async #finishImport(ack: CommandAck): Promise<void> {
    if (ack.type !== 'collectionImported') throw new Error(`unexpected answer ${ack.type}`);
    this.collections.apply(ack.collection);
    if (ack.skipped.length > 0) {
      await this.dialogs.inform(
        { key: 'import.done', args: {} },
        { key: 'import.skipped_intro', args: {} },
        ack.skipped,
      );
    }
  }

  /**
   * Writes a collection in `format` where the user chooses and lists what
   * the format has no place for (secret values are never written).
   * Playwright tests take the variables of the chosen environment.
   */
  async exportCollection(collectionId: string, format: ExportFormat = 'postman'): Promise<void> {
    const collection = this.collections.find(collectionId);
    if (!collection) return;
    const file = await this.#api.pickSaveFile(exportOptions(collection.name, format));
    if (!file) return;
    this.collections.error = null;
    const environmentId = this.environments.of(collection)?.id ?? null;
    try {
      const ack = await this.#api.execute({
        type: 'exportCollection',
        collectionId,
        format,
        file,
        ...(format === 'playwright' ? { environmentId } : {}),
      });
      if (ack.type !== 'collectionExported') throw new Error(`unexpected answer ${ack.type}`);
      if (ack.leftOut.length > 0) {
        await this.dialogs.inform(
          { key: 'export.done', args: {} },
          { key: 'export.left_out_intro', args: {} },
          ack.leftOut,
        );
      }
    } catch (error) {
      this.collections.error = toUserText(error);
    }
  }

  /** Saves an unsaved collection where the user chooses. */
  async saveCollectionAs(collectionId: string): Promise<void> {
    const path = await this.#api.pickFolder(targetOptions());
    if (!path) return;
    const saved = await this.collections.run({ type: 'saveCollectionAs', collectionId, path });
    if (saved) await this.#intoProject(saved.collection, false);
  }

  async closeCollection(collectionId: string): Promise<void> {
    const dirty = this.tabs.all.some((tab) => tab.isFor(collectionId) && tab.dirty);
    if (dirty && !(await this.#confirmDiscard())) return;
    const unsaved = this.collections.find(collectionId)?.temporary === true;
    if (
      unsaved &&
      !(await this.dialogs.confirm(
        { key: 'dialog.discard_collection', args: {} },
        { key: 'dialog.discard_collection_message', args: {} },
      ))
    ) {
      return;
    }
    this.tabs.closeCollection(collectionId);
    await this.collections.close(collectionId);
    if (this.navigation.area === 'update' && !this.sourceUpdate.collection) this.go('requests');
  }

  async openRequest(collectionId: string, requestId: string): Promise<void> {
    this.collections.error = null;
    try {
      await this.tabs.openSaved(collectionId, requestId);
    } catch (error) {
      this.collections.error = toUserText(error);
    }
  }

  async newRequest(collectionId: string, parentId: string): Promise<void> {
    const name = await this.dialogs.askName({ key: 'dialog.new_request', args: {} });
    if (!name) return;
    const changed = await this.collections.run({
      type: 'createRequest',
      collectionId,
      parentId,
      name,
    });
    if (!changed?.createdId) return;
    this.folding.unfold(collectionId);
    await this.openRequest(collectionId, changed.createdId);
  }

  async newFolder(collectionId: string, parentId: string): Promise<void> {
    const name = await this.dialogs.askName({ key: 'dialog.new_folder', args: {} });
    if (!name) return;
    await this.collections.run({ type: 'createFolder', collectionId, parentId, name });
    this.folding.unfold(collectionId);
  }

  /** XML the request in front answered or, by its examples, could answer. */
  #xmlResponses(): string[] {
    const tab = this.tabs.active;
    if (!tab) return [];
    // Kept once loaded; they are there when the next suggestion is asked for.
    void this.examples.load(tab);
    const examples = (tab.examples ?? []).map(({ response }) => response.body);
    const received = tab.outcome?.kind === 'completed' ? [tab.outcome.body] : [];
    return [...received, ...examples].filter(({ xml }) => xml).map(({ text }) => text);
  }

  /** Renames the collection itself; its folder on disk keeps its name. */
  async renameCollection({ id, name: before }: CollectionView): Promise<void> {
    const name = await this.dialogs.askName({ key: 'dialog.rename', args: {} }, before);
    if (!name || name === before) return;
    await this.collections.run({ type: 'renameItem', collectionId: id, itemId: id, name });
  }

  async rename(collectionId: string, item: TreeItemView): Promise<void> {
    const name = await this.dialogs.askName({ key: 'dialog.rename', args: {} }, item.name);
    if (!name || name === item.name) return;
    const changed = await this.collections.run({
      type: 'renameItem',
      collectionId,
      itemId: item.id,
      name,
    });
    if (changed && item.kind === 'request') this.tabs.renamed(collectionId, item.id, name);
  }

  /** Copies a request or folder (with everything in it) right after it. */
  async duplicate(collectionId: string, item: TreeItemView): Promise<void> {
    await this.collections.run({
      type: 'duplicateItem',
      collectionId,
      itemId: item.id,
      name: i18n.t('collection.copy_name', { name: item.name }),
    });
  }

  /** Moves an item into the collection or folder `parentId` at `index`. */
  async move(collectionId: string, itemId: string, parentId: string, index: number): Promise<void> {
    await this.collections.run({ type: 'moveItem', collectionId, itemId, parentId, index });
  }

  /** Moves an item one place up (`-1`) or down (`1`) within its folder. */
  async moveBy(collectionId: string, item: TreeItemView, step: -1 | 1): Promise<void> {
    const collection = this.collections.find(collectionId);
    const place = collection && locate(collection, item.id);
    if (!place) return;
    const index = place.index + step;
    if (index < 0 || index >= place.count) return;
    await this.move(collectionId, item.id, place.parentId, index);
  }

  /** Asks for a folder (or the collection) and moves the item to its end. */
  async moveTo(collectionId: string, item: TreeItemView): Promise<void> {
    const collection = this.collections.find(collectionId);
    if (!collection) return;
    const targets = moveTargets(collection, item.id);
    const chosen = await this.dialogs.choose(
      { key: 'collection.move_to_title', args: { name: item.name } },
      { key: 'collection.move_to_label', args: {} },
      targets.map((target) => ({ value: target.id, label: target.label })),
    );
    const target = targets.find((candidate) => candidate.id === chosen);
    if (!target) return;
    await this.move(collectionId, item.id, target.id, target.count);
  }

  /** Ends a drag in the tree: moves the item where it was dropped. */
  async drop(): Promise<void> {
    const dropped = this.drag.release();
    if (!dropped) return;
    const collection = this.collections.find(dropped.source.collectionId);
    if (!collection) return;
    const place = dropPlace(
      collection,
      dropped.source.item.id,
      dropped.target.item,
      dropped.target.position,
    );
    if (!place) return;
    await this.move(collection.id, dropped.source.item.id, place.parentId, place.index);
  }

  async remove(collectionId: string, item: TreeItemView): Promise<void> {
    const ok = await this.dialogs.confirm(
      { key: 'dialog.delete', args: {} },
      { key: `dialog.delete_${item.kind}`, args: { name: item.name } },
    );
    if (!ok) return;
    const changed = await this.collections.run({
      type: 'deleteItem',
      collectionId,
      itemId: item.id,
    });
    if (changed) this.tabs.closeMissing(changed.collection);
  }

  /** A tab's request as code in `language`, exactly as it would be sent. */
  snippetFor(tab: RequestTab, language: SnippetLanguage): Promise<string | null> {
    return this.curl.snippet(tab, this.tabs.outgoing(tab, this.#context(tab)), language);
  }

  /**
   * Saves the body of the response shown in a tab, byte for byte, where the
   * user chooses (the file name suggested from its content type).
   */
  async saveResponse(tab: RequestTab): Promise<void> {
    const outcome = tab.outcome;
    if (tab.outcomeRun === null || outcome?.kind !== 'completed') return;
    const file = await this.#api.pickSaveFile(responseOptions(outcome.headers));
    if (!file) return;
    tab.error = null;
    try {
      const ack = await this.#api.execute({
        type: 'saveResponseBody',
        runId: tab.outcomeRun,
        file,
      });
      if (ack.type !== 'responseSaved') throw new Error(`unexpected answer ${ack.type}`);
    } catch (error) {
      tab.error = toUserText(error);
    }
  }

  /** A tab's request as a cURL command, exactly as it would be sent. */
  curlFor(tab: RequestTab): Promise<string | null> {
    return this.curl.command(tab, this.tabs.outgoing(tab, this.#context(tab)));
  }

  /** Sends a tab's request in its collection with the chosen environment. */
  /** Sends the request; for a WebSocket: connects, or sends a message. */
  send(tab: RequestTab): Promise<void> {
    const context = this.#context(tab);
    if (!this.isSocket(tab)) {
      tab.environment = this.environments.pathOf(this.collectionOf(tab));
      return this.tabs.send(tab, context);
    }
    const request = this.tabs.outgoing(tab, context);
    return tab.socket?.active
      ? this.tabs.sockets.send(tab, request)
      : this.tabs.sockets.open(tab, request);
  }

  /** What the tab's response can be compared with: earlier ones, then examples. */
  comparables(tab: RequestTab): Comparable[] {
    const earlier = tab.received
      .filter(({ run }) => run !== tab.outcomeRun)
      .map(({ run, at, environment, response }) => ({
        id: `run-${run}`,
        label: [formatClock(at), ...(environment ? [environment] : []), response.status].join(
          ' · ',
        ),
        response,
        timed: true,
      }));
    const examples = (tab.examples ?? []).map(({ name, response }, index) => ({
      id: `example-${index}`,
      label: i18n.t('compare.example', { name }),
      response,
      timed: false,
    }));
    return [...earlier, ...examples];
  }

  /** Whether the tab is about a WebSocket: by its URL, or still connected. */
  isSocket(tab: RequestTab): boolean {
    return tab.socket?.active === true || isSocketUrl(tab.draft.url, this.variablesFor(tab));
  }

  /** Whether the tab is about a SignalR hub, by its URL. */
  isHub(tab: RequestTab): boolean {
    return isHubUrl(tab.draft.url, this.variablesFor(tab));
  }

  /** Whether the tab is about a gRPC call, by its URL. */
  isGrpc(tab: RequestTab): boolean {
    return isGrpcUrl(tab.draft.url, this.variablesFor(tab));
  }

  /** Lists the methods of the gRPC server the tab's URL points to. */
  openGrpcMethods(tab: RequestTab): Promise<void> {
    return this.grpcMethods.open(tab, this.tabs.outgoing(tab, this.#context(tab)));
  }

  /**
   * The values a tab's `{{variables}}` get, for the preview: collection,
   * environment, folders and the request itself, the stronger winning.
   */
  variablesFor(tab: RequestTab): Map<string, string> {
    const layers: VariableDraft[][] = [];
    const collection = this.collectionOf(tab);
    if (collection && tab.saved) {
      layers.push(collection.variables);
      layers.push(...this.environments.layers(collection).map(({ variables }) => variables));
      for (const folder of foldersAround(collection, tab.saved.requestId)) {
        layers.push(folder.variables);
      }
    }
    layers.push(tab.draft.variables);
    return scopeValues(layers);
  }

  /** The variables of a tab's request with where each comes from (see `variablesFor`). */
  variableInfo(tab: RequestTab): Map<string, VariableInfo> {
    const collection = tab.saved ? this.collectionOf(tab) : undefined;
    const around = collection && tab.saved ? this.#layers(collection, tab.saved.requestId) : [];
    const own: VariableLayer = { source: 'request', variables: tab.draft.variables };
    return withBuiltIn(scopeInfo([...around, own]));
  }

  /** The variables of a collection's or folder's page, likewise. */
  pageVariableInfo(page: DefaultsTab): Map<string, VariableInfo> {
    const { variables } = page.draft;
    const collection = this.collections.find(page.place.collectionId);
    if (!collection) return withBuiltIn(scopeInfo([{ source: 'collection', variables }]));
    const layers = this.#layers(collection, page.place.itemId);
    if (page.isCollection) layers[0] = { source: 'collection', variables };
    else layers.push({ source: 'folder', where: page.name, variables });
    return withBuiltIn(scopeInfo(layers));
  }

  /** The variables around the item `id`: collection, environment, folders. */
  #layers(collection: CollectionView, id: string): VariableLayer[] {
    return [
      { source: 'collection', variables: collection.variables },
      ...this.environments
        .layers(collection)
        .map(({ name, variables }) => ({ source: 'environment' as const, where: name, variables })),
      ...foldersAround(collection, id).map(({ name, variables }) => ({
        source: 'folder' as const,
        where: name,
        variables,
      })),
    ];
  }

  /** Opens the manual's page about variables. */
  async explainVariables(): Promise<void> {
    try {
      await this.#api.openPage('variables');
    } catch (error) {
      this.collections.error = toUserText(error);
    }
  }

  /** Names of the variables for the script being edited: of the collection or folder, or of the request in front. */
  #scriptVariables(): string[] {
    const { page } = this.tabs;
    if (page) {
      const collection = this.collections.find(page.place.collectionId);
      const environments = this.environments.layers(collection).map(({ variables }) => variables);
      const lists = [collection?.variables ?? [], ...environments, page.draft.variables];
      return [...scopeValues(lists).keys()].filter(Boolean);
    }
    const tab = this.tabs.active;
    if (!tab) return [];
    // Dynamic values are made when sending; scripts cannot read them.
    return [...this.variableInfo(tab)]
      .filter(([, { source }]) => source !== 'dynamic')
      .map(([name]) => name);
  }

  /**
   * Whether the server certificate is checked for a tab's request: its own
   * setting, else the innermost folder or the collection that has one; on
   * by default (as when sending, cdog_domain::tls).
   */
  checksCertificates(tab: RequestTab): boolean {
    const chain: CertificateCheckView[] = [tab.draft.certificateCheck];
    const collection = this.collectionOf(tab);
    if (collection && tab.saved) {
      const folders = foldersAround(collection, tab.saved.requestId).reverse();
      chain.push(...folders.map((folder) => folder.certificateCheck), collection.certificateCheck);
    }
    return (chain.find((check) => check !== 'inherit') ?? 'on') === 'on';
  }

  #context(tab: RequestTab): SendContext | null {
    const collection = this.collectionOf(tab);
    if (!collection || !tab.saved) return null;
    return {
      collectionId: collection.id,
      requestId: tab.saved.requestId,
      environmentId: this.environments.of(collection)?.id ?? null,
    };
  }

  /** Creates an environment, below the environment `parentId` if given. */
  async newEnvironment(collectionId: string, parentId: string | null = null): Promise<void> {
    const environments = this.collections.find(collectionId)?.environments ?? [];
    const name = await this.dialogs.askName(
      parentId === null
        ? { key: 'dialog.new_environment', args: {} }
        : {
            key: 'dialog.new_sub_environment',
            args: { name: environmentPath(environments, parentId) },
          },
    );
    if (!name) return;
    const changed = await this.collections.run({
      type: 'createEnvironment',
      collectionId,
      name,
      parentId,
    });
    if (!changed?.createdId) return;
    this.environments.choose(collectionId, changed.createdId);
    // The table shows it already.
    if (this.navigation.area !== 'environments') {
      this.editEnvironment(collectionId, changed.createdId);
    }
  }

  /** Opens the editor with a copy of an environment. */
  editEnvironment(collectionId: string, environmentId: string): void {
    const environment = this.collections
      .find(collectionId)
      ?.environments.find((candidate) => candidate.id === environmentId);
    if (environment) {
      this.collections.error = null;
      this.editing = { collectionId, draft: $state.snapshot(environment) };
    }
  }

  /** Saves the edited environment; the editor stays open if that fails. */
  async saveEnvironment(): Promise<void> {
    if (!this.editing) return;
    const { collectionId, draft } = this.editing;
    const changed = await this.collections.run({
      type: 'saveEnvironment',
      collectionId,
      environment: $state.snapshot(draft),
    });
    if (changed) this.editing = null;
  }

  async deleteEnvironment(): Promise<void> {
    if (!this.editing) return;
    const { collectionId, draft } = this.editing;
    const ok = await this.dialogs.confirm(
      { key: 'dialog.delete', args: {} },
      { key: 'dialog.delete_environment', args: { name: draft.name } },
    );
    if (!ok) return;
    const changed = await this.collections.run({
      type: 'deleteItem',
      collectionId,
      itemId: draft.id,
    });
    if (!changed) return;
    this.editing = null;
    if (this.environments.of(changed.collection) === null) {
      this.environments.choose(collectionId, null);
    }
  }

  async save(tab: RequestTab): Promise<void> {
    const collection = await this.tabs.save(tab);
    if (collection) this.collections.apply(collection);
  }

  closeTab(tab: AnyTab): Promise<void> {
    return this.closeTabs([tab]);
  }

  /** Closes tabs; asks once if any of them has unsaved changes. */
  async closeTabs(tabs: AnyTab[]): Promise<void> {
    if (tabs.some((tab) => tab.dirty) && !(await this.#confirmDiscard())) return;
    for (const { key } of tabs) this.tabs.dismiss(key);
  }

  /** Opens the tab closed last again; its request may be gone by now. */
  async reopenTab(): Promise<void> {
    try {
      await this.tabs.reopen();
    } catch (error) {
      this.collections.error = toUserText(error);
    }
  }

  /**
   * Whether the app may be closed: asks if something would be lost. Drafts of
   * requests and flows would not, they are there again at the next start.
   */
  async mayQuit(): Promise<boolean> {
    // Closing the window again does not ask twice.
    if (this.#quitting) return false;
    this.rememberTabs();
    this.flows.rememberDraft();
    const lost = [
      ...this.collections.collections
        .filter(({ temporary }) => temporary)
        .map(({ name }) => ({ key: 'quit.collection', args: { name } })),
      ...this.environmentTable.unsaved.map((id) => ({
        key: 'quit.environments',
        args: { name: this.collections.find(id)?.name ?? '' },
      })),
    ];
    if (lost.length === 0) return true;
    this.#quitting = true;
    try {
      return await this.dialogs.confirm(
        { key: 'quit.title', args: {} },
        { key: 'quit.message', args: {} },
        { items: lost, ok: { key: 'quit.anyway', args: {} } },
      );
    } finally {
      this.#quitting = false;
    }
  }

  #confirmDiscard(): Promise<boolean> {
    return this.dialogs.confirm(
      { key: 'dialog.discard', args: {} },
      { key: 'dialog.discard_message', args: {} },
    );
  }
}
