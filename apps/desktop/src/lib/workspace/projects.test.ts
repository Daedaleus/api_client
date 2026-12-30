import { describe, expect, it, vi } from 'vitest';

import { FakeApi, changed, memoryStorage, shop } from '../../test/fake-api';
import { i18n } from '../i18n/i18n.svelte';
import type { MenuEntry, MenuItem } from '../menu';
import type { CollectionView, CommandAck, ProjectView } from '../types';
import { collectionMenu, projectMenu } from './menus';
import { isInside, sameFolder } from './projects.svelte';
import { Workspace } from './workspace.svelte';

const SHOP = 'C:\\work\\shop';
const BANK = 'C:\\work\\bank';
const BOTH = [SHOP, BANK];

const collection = (id: string, name: string, root: string): CollectionView => ({
  ...shop(),
  id,
  name,
  root,
  temporary: false,
});
const shopView = () => collection('c1', 'Shop', SHOP);
const bankView = () => collection('c2', 'Bank', BANK);

function project(collections: string[], more: Partial<ProjectView> = {}): ProjectView {
  return { root: 'C:\\work', name: 'Work', collections, readOnly: false, ...more };
}
const answer = (view: ProjectView): CommandAck => ({ type: 'projectChanged', project: view });
const fail = (key: string) => ({ fail: { key, args: {} } });

function setup(stored: Record<string, string> = {}) {
  i18n.setLocale('en');
  const api = new FakeApi();
  const storage = memoryStorage(stored);
  return { api, storage, workspace: new Workspace(api, storage) };
}

/** With `Shop` open and the project `Work` chosen, which lists it. */
async function chosen(more: Partial<ProjectView> = {}) {
  const made = setup();
  made.workspace.collections.apply(shopView());
  made.api.answers.push(answer(project([SHOP], more)));
  await made.workspace.chooseProject('C:\\work');
  return made;
}

const names = (workspace: Workspace) => workspace.navigation.available.map(({ name }) => name);

/** Answers the next dialog. */
async function reply(workspace: Workspace, value: string | boolean) {
  await vi.waitFor(() => expect(workspace.dialogs.current).not.toBeNull());
  (workspace.dialogs.current!.answer as (value: string | boolean) => void)(value);
}

function find(items: MenuItem[], id: string, label?: string): MenuEntry | undefined {
  for (const item of items) {
    if (item.kind !== 'entry') continue;
    if (item.id === id && (label === undefined || item.label === label)) return item;
    const inside = find(item.items ?? [], id, label);
    if (inside) return inside;
  }
  return undefined;
}

describe('folders', () => {
  it('are compared as the system does', () => {
    expect(sameFolder('C:\\Work\\shop\\', 'c:/work/Shop')).toBe(true);
    expect(sameFolder('/work/shop', '/work/Shop')).toBe(false);
    expect(isInside('C:\\work\\shop', 'c:/work')).toBe(true);
    expect(isInside('/work/shop', '/work')).toBe(true);
    expect(isInside('/workshop', '/work')).toBe(false);
  });
});

describe('projects', () => {
  it('open their collections and show only them', async () => {
    const { api, workspace, storage } = setup();
    workspace.collections.apply(shopView());
    workspace.collections.apply(collection('c3', 'Other', 'D:\\other'));
    api.answers.push(answer(project(BOTH)), changed(bankView()));
    await workspace.chooseProject('C:\\work');
    // Shop is open already.
    expect(api.commands).toEqual([
      { type: 'openProject', path: 'C:\\work' },
      { type: 'openCollection', path: BANK },
    ]);
    expect(names(workspace)).toEqual(['Shop', 'Bank']);

    // An unsaved import would be lost out of sight.
    workspace.collections.apply({ ...collection('c4', 'Import', 'T:\\x'), temporary: true });
    expect(names(workspace)).toEqual(['Shop', 'Bank', 'Import']);

    expect(storage.getItem('currentProject')).toBe('"C:\\\\work"');
    await workspace.chooseProject(null);
    expect(names(workspace)).toHaveLength(4);
    expect(storage.getItem('currentProject')).toBe('null');
    expect(workspace.projects.known).toEqual([{ root: 'C:\\work', name: 'Work' }]);
  });

  it('come back with the next start', async () => {
    const { storage } = await chosen();
    const next = setup(Object.fromEntries(storage.data));
    next.api.answers.push(changed(shopView()), answer(project([SHOP])));
    next.api.queryAnswers.push({ type: 'settingsProblem', problem: null } as never);
    await next.workspace.restore().catch(() => undefined);
    expect(next.workspace.projects.current?.name).toBe('Work');
  });

  it('say which collections are missing', async () => {
    const { api, workspace } = setup();
    api.answers.push(answer(project([SHOP])), fail('error.not_a_collection'));
    await workspace.chooseProject('C:\\work');
    expect(workspace.collections.error?.key).toBe('error.not_a_collection');

    const missing = fail('error.store_io');
    api.answers.push(answer(project(BOTH)), missing, missing);
    await workspace.chooseProject('C:\\work');
    expect(workspace.collections.error).toEqual({
      key: 'project.not_opened',
      args: { paths: `${SHOP}, ${BANK}` },
    });
  });

  it('stay as they are if another cannot be opened', async () => {
    const { api, workspace } = await chosen();
    api.answers.push(fail('error.not_a_project'));
    await workspace.chooseProject('D:\\gone');
    expect(workspace.projects.current?.name).toBe('Work');
    expect(workspace.collections.error?.key).toBe('error.not_a_project');
  });

  it('follow changes others made to the file', async () => {
    const { api, workspace } = await chosen();
    await workspace.collections.close('c1').catch(() => undefined);
    api.answers.length = 0;
    // Only what is new is opened: the user closed Shop.
    api.answers.push(answer(project(BOTH)), changed(bankView()));
    await workspace.projects.reload();
    expect(names(workspace)).toEqual(['Bank']);

    api.answers.push(answer(project(BOTH)));
    await workspace.projects.reload();

    // An unreadable file is reported once.
    api.answers.push(fail('error.store_damaged'), fail('error.store_damaged'));
    await workspace.projects.reload();
    expect(workspace.collections.error?.key).toBe('error.store_damaged');
    workspace.collections.error = null;
    await workspace.projects.reload();
    expect(workspace.collections.error).toBeNull();
  });

  it('are created with the open collections in their folder', async () => {
    const { api, workspace } = setup();
    workspace.collections.apply(shopView());
    workspace.collections.apply(collection('c3', 'Other', 'D:\\other'));
    api.folder = 'C:\\work';
    api.answers.push(answer(project([])), answer(project([SHOP])));
    const done = workspace.createProject();
    await reply(workspace, 'Work');
    await done;
    expect(api.commands).toEqual([
      { type: 'createProject', path: 'C:\\work', name: 'Work' },
      { type: 'addToProject', path: 'C:\\work', collection: SHOP },
    ]);
    expect(names(workspace)).toEqual(['Shop']);
  });

  it('take in what is created while they are chosen', async () => {
    const { api, workspace } = await chosen();
    api.folder = BANK;
    api.answers.push(changed(bankView()), answer(project(BOTH)));
    const done = workspace.createCollection();
    await reply(workspace, 'Bank');
    await done;
    expect(names(workspace)).toEqual(['Shop', 'Bank']);
  });

  it('ask before taking in what is opened', async () => {
    const { api, workspace } = await chosen();
    api.answers.push(changed(bankView()), answer(project(BOTH)));
    let done = workspace.openFolder(BANK);
    await reply(workspace, true);
    await done;
    expect(names(workspace)).toEqual(['Shop', 'Bank']);

    // Without it the collection must not stay hidden.
    api.answers.push(changed(collection('c3', 'Other', 'D:\\other')));
    done = workspace.openFolder('D:\\other');
    await reply(workspace, false);
    await done;
    expect(workspace.projects.current).toBeNull();
    expect(names(workspace)).toHaveLength(3);
  });

  it('are left for a collection that cannot be added', async () => {
    const { api, workspace } = await chosen();
    api.answers.push(changed(bankView()), fail('error.other_drive'));
    const done = workspace.openFolder(BANK);
    await reply(workspace, true);
    await done;
    expect(workspace.projects.current).toBeNull();
    expect(workspace.collections.error?.key).toBe('error.other_drive');
  });

  it('from a newer version are not changed', async () => {
    const { api, workspace } = await chosen({ readOnly: true });
    api.answers.push(changed(bankView()));
    await workspace.openFolder(BANK);
    expect(workspace.dialogs.current).toBeNull();
    expect(workspace.projects.current).toBeNull();
  });

  it('open from a folder that holds no collection', async () => {
    const { api, workspace } = setup();
    api.folder = 'C:\\work';
    api.answers.push(fail('error.not_a_collection'), answer(project([])));
    await workspace.openCollection();
    expect(workspace.projects.current?.name).toBe('Work');

    api.answers.push(fail('error.not_a_collection'), fail('error.not_a_project'));
    await workspace.openCollection();
    expect(workspace.collections.error?.key).toBe('error.not_a_collection');

    api.answers.push(answer(project([], { name: 'Again' })));
    await workspace.openProject();
    expect(workspace.projects.current?.name).toBe('Again');
  });

  it('lead flows and runs to their own collections', async () => {
    const { api, workspace } = setup();
    workspace.collections.apply(collection('c3', 'Other', 'D:\\other'));
    workspace.collections.apply(shopView());
    workspace.openRunner('c3', 'c3', 'Other');
    api.answers.push(answer(project([SHOP])));
    await workspace.chooseProject('C:\\work');
    expect(workspace.runner.shown?.collectionId).toBe('c1');

    // An empty one has nothing to run.
    api.answers.push(answer(project([], { root: 'C:\\empty' })));
    await workspace.chooseProject('C:\\empty');
    expect(workspace.navigation.area).toBe('requests');
  });
});

describe('project menus', () => {
  it('choose, rename and forget', async () => {
    const { api, workspace } = await chosen();
    let menu = projectMenu(workspace);
    // The chosen one is on the button already.
    expect(find(menu, 'project')).toBeUndefined();
    find(menu, 'rename-project')!.onSelect!();
    api.answers.push(answer(project([SHOP], { name: 'Play' })));
    await reply(workspace, 'Play');
    await vi.waitFor(() => expect(workspace.projects.current?.name).toBe('Play'));

    find(menu, 'no-project')!.onSelect!();
    menu = projectMenu(workspace);
    expect(find(menu, 'project')?.label).toBe('Play');
    expect(find(menu, 'forget-project')).toBeUndefined();

    api.answers.push(answer(project([SHOP])));
    await workspace.chooseProject('C:\\work');
    find(projectMenu(workspace), 'forget-project')!.onSelect!();
    expect(workspace.projects.known).toEqual([]);
    expect(workspace.projects.current).toBeNull();
  });

  it('add and remove collections', async () => {
    const { api, workspace } = await chosen();
    workspace.collections.apply(bankView());
    api.answers.push(answer(project(BOTH)));
    find(projectMenu(workspace), 'add-collection', 'Bank')!.onSelect!();
    await vi.waitFor(() => expect(names(workspace)).toEqual(['Shop', 'Bank']));

    api.answers.push(answer(project([SHOP])));
    find(collectionMenu(workspace, bankView()), 'leave-project')!.onSelect!();
    await vi.waitFor(() => expect(names(workspace)).toEqual(['Shop']));

    api.answers.push(answer(project(BOTH)));
    find(collectionMenu(workspace, bankView()), 'into-project', 'Work')!.onSelect!();
    await vi.waitFor(() => expect(names(workspace)).toEqual(['Shop', 'Bank']));
  });

  it('change nothing in a project from a newer version', async () => {
    const { workspace } = await chosen({ readOnly: true });
    expect(find(projectMenu(workspace), 'rename-project')).toBeUndefined();
    expect(find(collectionMenu(workspace, shopView()), 'leave-project')).toBeUndefined();
    expect(find(collectionMenu(workspace, shopView()), 'into')).toBeUndefined();
  });

  it('create a project from a collection', async () => {
    const { api, workspace } = setup();
    workspace.collections.apply(shopView());
    api.folder = 'D:\\new';
    const root = 'D:\\new';
    api.answers.push(answer(project([], { root })), fail('error.other_drive'));
    find(collectionMenu(workspace, shopView()), 'into-new-project')!.onSelect!();
    await reply(workspace, 'New');
    await vi.waitFor(() => expect(workspace.collections.error?.key).toBe('error.other_drive'));
    expect(api.commands.at(-1)).toMatchObject({ type: 'addToProject', collection: SHOP });
  });
});
