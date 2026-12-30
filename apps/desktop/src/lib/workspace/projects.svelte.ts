// Projects: which collections belong together. A project is a file
// (`project.toml`) that a team shares; the app remembers which projects it
// knows and which one is chosen.

import type { Api } from '../api';
import { toUserText } from '../errors';
import { type KeyValueStorage, readJson, writeJson } from '../storage';
import type { CollectionView, Command, ProjectView, UserText } from '../types';
import type { CollectionsState } from './collections.svelte';

const KNOWN_KEY = 'projects';
const CURRENT_KEY = 'currentProject';

/** A project the app has seen, by its folder. */
export interface KnownProject {
  root: string;
  name: string;
}

function isKnownList(value: unknown): value is KnownProject[] {
  return (
    Array.isArray(value) &&
    value.every(
      (entry: Partial<KnownProject> | null) =>
        typeof entry?.root === 'string' && typeof entry.name === 'string',
    )
  );
}

function isRoot(value: unknown): value is string | null {
  return value === null || typeof value === 'string';
}

/** `path` in one spelling: Windows takes both separators and any case. */
function folderKey(path: string): string {
  const trimmed = path.replace(/[\\/]+$/, '');
  return /^([a-z]:|\\\\)/i.test(trimmed) ? trimmed.replaceAll('/', '\\').toLowerCase() : trimmed;
}

/** Whether both paths name the same folder. */
export function sameFolder(a: string, b: string): boolean {
  return folderKey(a) === folderKey(b);
}

/** Whether `path` is `folder` or inside it. */
export function isInside(path: string, folder: string): boolean {
  const [inner, outer] = [folderKey(path), folderKey(folder)];
  return inner === outer || inner.startsWith(`${outer}\\`) || inner.startsWith(`${outer}/`);
}

export class ProjectsState {
  /** All projects to choose from, by name. */
  known = $state<KnownProject[]>([]);
  /** The chosen project; without one every open collection is shown. */
  current = $state<ProjectView | null>(null);

  readonly #api: Api;
  readonly #storage: KeyValueStorage | null;
  readonly #collections: CollectionsState;
  /** The last reload failed: reported once, not on every try. */
  #unreadable = false;

  constructor(api: Api, storage: KeyValueStorage | null, collections: CollectionsState) {
    this.#api = api;
    this.#storage = storage;
    this.#collections = collections;
    this.known = readJson(storage, KNOWN_KEY, [], isKnownList);
  }

  /** Whether the chosen project shows `collection`; unsaved ones belong nowhere yet. */
  shows({ root, temporary }: CollectionView): boolean {
    return this.current === null || temporary || this.lists(root);
  }

  /** Whether the chosen project lists the collection in `root`. */
  lists(root: string): boolean {
    return this.current?.collections.some((other) => sameFolder(other, root)) ?? false;
  }

  /** Chooses the project of the last session again. */
  async restore(): Promise<void> {
    const root = readJson(this.#storage, CURRENT_KEY, null, isRoot);
    if (root !== null) await this.open(root);
  }

  /** Chooses the project in `root` and opens its collections. */
  async open(root: string): Promise<boolean> {
    const project = await this.#run({ type: 'openProject', path: root });
    if (!project) return false;
    this.#choose(project);
    await this.#openCollections(project.collections);
    return true;
  }

  /** Shows all open collections again. */
  leave(): void {
    this.#choose(null);
  }

  /** Creates a project in `root` and chooses it. */
  async create(root: string, name: string): Promise<boolean> {
    const project = await this.#run({ type: 'createProject', path: root, name });
    if (project) this.#choose(project);
    return project !== null;
  }

  async rename(name: string): Promise<void> {
    if (!this.current) return;
    await this.#run({ type: 'renameProject', path: this.current.root, name });
  }

  /** Adds the collection in `collection` to the project in `root`. */
  async add(root: string, collection: string): Promise<boolean> {
    return (await this.#run({ type: 'addToProject', path: root, collection })) !== null;
  }

  /** Takes a collection out of the chosen project; its files stay. */
  async remove(collection: string): Promise<void> {
    if (!this.current) return;
    await this.#run({ type: 'removeFromProject', path: this.current.root, collection });
  }

  /** Takes a project off the list; its files stay. */
  forget(root: string): void {
    if (this.current && sameFolder(this.current.root, root)) this.leave();
    this.#setKnown(this.known.filter((other) => !sameFolder(other.root, root)));
  }

  /**
   * Reads the chosen project again: someone may have changed it (`git
   * pull`). Collections that are new in it are opened; ones the user closed
   * stay closed.
   */
  async reload(): Promise<void> {
    const before = this.current;
    if (!before) return;
    try {
      const project = await this.#execute({ type: 'openProject', path: before.root });
      this.#unreadable = false;
      // Changed in the app or left meanwhile: that is newer.
      if (this.current !== before) return;
      if (JSON.stringify(project) === JSON.stringify(before)) return;
      this.#take(project);
      await this.#openCollections(
        project.collections.filter(
          (root) => !before.collections.some((other) => sameFolder(other, root)),
        ),
      );
    } catch (error) {
      if (!this.#unreadable) this.#collections.error = toUserText(error);
      this.#unreadable = true;
    }
  }

  /** Opens the ones that are not open yet and says which could not be opened. */
  async #openCollections(roots: string[]): Promise<void> {
    const failed: { root: string; error: UserText }[] = [];
    for (const path of roots) {
      if (this.#collections.collections.some(({ root }) => sameFolder(root, path))) continue;
      await this.#collections.run({ type: 'openCollection', path });
      const { error } = this.#collections;
      if (error) failed.push({ root: path, error });
    }
    const [first] = failed;
    if (!first) return;
    this.#collections.error =
      failed.length === 1
        ? first.error
        : { key: 'project.not_opened', args: { paths: failed.map(({ root }) => root).join(', ') } };
  }

  async #run(command: Command): Promise<ProjectView | null> {
    this.#collections.error = null;
    try {
      const project = await this.#execute(command);
      this.#take(project);
      return project;
    } catch (error) {
      this.#collections.error = toUserText(error);
      return null;
    }
  }

  async #execute(command: Command): Promise<ProjectView> {
    const ack = await this.#api.execute(command);
    if (ack.type !== 'projectChanged') throw new Error(`unexpected answer ${ack.type}`);
    return ack.project;
  }

  /** Takes over what a project looks like now. */
  #take(project: ProjectView): void {
    const { root, name } = project;
    if (this.current && sameFolder(this.current.root, root)) this.current = project;
    const others = this.known.filter((other) => !sameFolder(other.root, root));
    this.#setKnown([...others, { root, name }].sort((a, b) => a.name.localeCompare(b.name)));
  }

  #choose(project: ProjectView | null): void {
    this.current = project;
    this.#unreadable = false;
    writeJson(this.#storage, CURRENT_KEY, project?.root ?? null);
  }

  #setKnown(known: KnownProject[]): void {
    this.known = known;
    writeJson(this.#storage, KNOWN_KEY, known);
  }
}
