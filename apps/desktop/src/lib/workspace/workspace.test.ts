import { describe, expect, it, vi } from 'vitest';

import { FakeApi, OK, changed, memoryStorage, shop } from '../../test/fake-api';
import type { ResponseView, TreeItemView } from '../types';
import { tabMenu } from './menus';
import { Workspace } from './workspace.svelte';

/** A workspace with `Shop` open. */
async function setup() {
  const api = new FakeApi();
  const workspace = new Workspace(api, memoryStorage());
  workspace.collections.apply(shop());
  return { api, workspace };
}

/** Waits until the action under test opens its dialog. */
function openDialog(workspace: Workspace) {
  return vi.waitFor(() => {
    const dialog = workspace.dialogs.current;
    if (!dialog) throw new Error('no dialog open yet');
    return dialog;
  });
}

/** Answers the dialog as soon as the action opens it. */
async function answer(workspace: Workspace, value: string | boolean | null) {
  const dialog = await openDialog(workspace);
  if (dialog.kind === 'name' || dialog.kind === 'choose') dialog.answer(value as string | null);
  else if (dialog.kind !== 'login') dialog.answer(value as boolean);
}

const health: TreeItemView = shop().items[1]!;

describe('Workspace', () => {
  it('duplicates and moves items in the tree', async () => {
    const { api, workspace } = await setup();
    const login = (shop().items[0] as Extract<TreeItemView, { kind: 'folder' }>).items[0]!;

    api.answers.push(changed(shop()));
    await workspace.duplicate('c1', login);
    expect(api.commands.at(-1)).toEqual({
      type: 'duplicateItem',
      collectionId: 'c1',
      itemId: 'r1',
      name: 'Login (copy)',
    });

    // Health is second at the top level: up is first, down is impossible.
    api.answers.push(changed(shop()));
    await workspace.moveBy('c1', health, -1);
    expect(api.commands.at(-1)).toEqual({
      type: 'moveItem',
      collectionId: 'c1',
      itemId: 'r2',
      parentId: 'c1',
      index: 0,
    });
    const before = api.commands.length;
    await workspace.moveBy('c1', health, 1);
    await workspace.moveBy('missing', health, 1);
    expect(api.commands).toHaveLength(before);

    // Into a folder chosen in a dialog, at its end.
    api.answers.push(changed(shop()));
    const moving = workspace.moveTo('c1', health);
    const dialog = await openDialog(workspace);
    expect(dialog.kind === 'choose' && dialog.options.map((option) => option.label)).toEqual([
      'Shop',
      'Shop / Auth',
    ]);
    await answer(workspace, 'f1');
    await moving;
    expect(api.commands.at(-1)).toMatchObject({ type: 'moveItem', parentId: 'f1', index: 1 });
    const cancelled = workspace.moveTo('c1', health);
    await answer(workspace, null);
    await cancelled;
    expect(api.commands.at(-1)).toMatchObject({ parentId: 'f1' });

    // Dragged onto the Auth folder: into it.
    workspace.drag.press('c1', health, 0, 0);
    workspace.drag.move(10, 10);
    workspace.drag.hover({ collectionId: 'c1', item: shop().items[0]!, position: 'inside' });
    api.answers.push(changed(shop()));
    await workspace.drop();
    expect(api.commands.at(-1)).toMatchObject({ itemId: 'r2', parentId: 'f1', index: 1 });
    // A press without moving is no drag.
    workspace.drag.press('c1', health, 0, 0);
    const count = api.commands.length;
    await workspace.drop();
    expect(api.commands).toHaveLength(count);
  });

  it('routes run results from the backend to the tabs', async () => {
    const { api, workspace } = await setup();
    const stop = await workspace.connect();
    await workspace.tabs.send(workspace.tabs.openScratch());
    api.emit(1, OK);
    expect(workspace.tabs.active?.outcome).toEqual(OK);
    stop();
    expect(api.unsubscribed).toBe(true);
  });

  it('opens and creates collections in picked folders', async () => {
    const { api, workspace } = await setup();
    await workspace.openCollection();
    expect(api.commands).toHaveLength(0);

    api.folder = 'C:\\apis\\billing';
    api.answers.push(changed({ ...shop(), id: 'c2', name: 'Billing' }));
    await workspace.openCollection();
    expect(api.commands.at(-1)).toEqual({ type: 'openCollection', path: 'C:\\apis\\billing' });

    const creating = workspace.createCollection();
    await openDialog(workspace);
    expect(workspace.dialogs.current).toMatchObject({ kind: 'name', value: 'billing' });
    api.answers.push(changed({ ...shop(), id: 'c3', name: 'Payments' }));
    await answer(workspace, 'Payments');
    await creating;
    expect(api.commands.at(-1)).toEqual({
      type: 'createCollection',
      path: 'C:\\apis\\billing',
      name: 'Payments',
    });
    expect(workspace.collections.collections).toHaveLength(3);
  });

  it('cancelling a dialog changes nothing', async () => {
    const { api, workspace } = await setup();
    api.folder = 'C:\\x';
    const creating = workspace.createCollection();
    await answer(workspace, null);
    await creating;

    api.folder = null;
    await workspace.createCollection();

    const naming = workspace.newRequest('c1', 'c1');
    await answer(workspace, '   ');
    await naming;
    expect(api.commands).toHaveLength(0);
  });

  it('creates requests and opens them', async () => {
    const { api, workspace } = await setup();
    api.answers.push(changed(shop(), 'r7'));
    const creating = workspace.newRequest('c1', 'f1');
    await answer(workspace, 'Logout');
    await creating;
    expect(api.commands[0]).toEqual({
      type: 'createRequest',
      collectionId: 'c1',
      parentId: 'f1',
      name: 'Logout',
    });
    expect(workspace.tabs.active?.saved).toEqual({ collectionId: 'c1', requestId: 'r7' });
  });

  it('creates folders', async () => {
    const { api, workspace } = await setup();
    api.answers.push(changed(shop(), 'f9'));
    const creating = workspace.newFolder('c1', 'c1');
    await answer(workspace, 'Orders');
    await creating;
    expect(api.commands[0]).toMatchObject({ type: 'createFolder', name: 'Orders' });
  });

  it('renames items and open tabs follow', async () => {
    const { api, workspace } = await setup();
    await workspace.openRequest('c1', 'r2');
    api.answers.push(changed(shop()));
    const renaming = workspace.rename('c1', health);
    await openDialog(workspace);
    expect(workspace.dialogs.current).toMatchObject({ value: 'Health' });
    await answer(workspace, 'Ping');
    await renaming;
    expect(api.commands[0]).toEqual({
      type: 'renameItem',
      collectionId: 'c1',
      itemId: 'r2',
      name: 'Ping',
    });
    expect(workspace.tabs.active?.draft.name).toBe('Ping');

    // The same name changes nothing.
    const same = workspace.rename('c1', health);
    await answer(workspace, 'Health');
    await same;
    expect(api.commands).toHaveLength(1);
  });

  it('deletes after confirmation and closes the tabs of deleted requests', async () => {
    const { api, workspace } = await setup();
    await workspace.openRequest('c1', 'r2');
    const declined = workspace.remove('c1', health);
    await openDialog(workspace);
    expect(workspace.dialogs.current).toMatchObject({
      kind: 'confirm',
      message: { key: 'dialog.delete_request', args: { name: 'Health' } },
    });
    await answer(workspace, false);
    await declined;
    expect(api.commands).toHaveLength(0);

    const withoutHealth = { ...shop(), items: shop().items.slice(0, 1) };
    api.answers.push(changed(withoutHealth));
    const deleting = workspace.remove('c1', health);
    await answer(workspace, true);
    await deleting;
    expect(api.commands[0]).toEqual({ type: 'deleteItem', collectionId: 'c1', itemId: 'r2' });
    expect(workspace.tabs.tabs.some((tab) => tab.isFor('c1', 'r2'))).toBe(false);
  });

  it('asks before closing tabs or collections with unsaved changes', async () => {
    const { api, workspace } = await setup();
    await workspace.openRequest('c1', 'r2');
    const tab = workspace.tabs.active!;
    tab.draft.url = 'changed';

    const keep = workspace.closeTab(tab);
    await answer(workspace, false);
    await keep;
    expect(workspace.tabs.tabs).toContain(tab);

    const keepCollection = workspace.closeCollection('c1');
    await answer(workspace, false);
    await keepCollection;
    expect(workspace.collections.collections).toHaveLength(1);

    api.answers.push({ type: 'collectionClosed', collectionId: 'c1' });
    const closing = workspace.closeCollection('c1');
    await answer(workspace, true);
    await closing;
    expect(workspace.collections.collections).toHaveLength(0);
    expect(workspace.tabs.tabs).not.toContain(tab);
  });

  it('asks before quitting only if something would be lost', async () => {
    const { workspace } = await setup();
    await workspace.openRequest('c1', 'r2');
    // A draft is there again at the next start.
    workspace.tabs.active!.draft.url = 'changed';
    expect(await workspace.mayQuit()).toBe(true);

    workspace.collections.collections[0]!.temporary = true;
    const staying = workspace.mayQuit();
    expect(workspace.dialogs.current).toMatchObject({
      items: [{ key: 'quit.collection', args: { name: 'Shop' } }],
    });
    // Closing the window once more does not ask twice.
    expect(await workspace.mayQuit()).toBe(false);
    await answer(workspace, false);
    expect(await staying).toBe(false);

    const quitting = workspace.mayQuit();
    await answer(workspace, true);
    expect(await quitting).toBe(true);
  });

  it('compares with earlier responses and examples', async () => {
    const { api, workspace } = await setup();
    await workspace.connect();
    await workspace.openRequest('c1', 'r2');
    const tab = workspace.tabs.active!;
    workspace.environments.choose('c1', 'e1');
    api.emitBeforeAck = OK;
    await workspace.send(tab);
    expect(workspace.comparables(tab)).toEqual([]);
    await workspace.send(tab);
    tab.examples = [{ name: 'Good', response: { ...OK } as ResponseView }];
    const [earlier, example] = workspace.comparables(tab);
    expect(earlier?.label).toMatch(/Dev · 200$/);
    expect(example).toMatchObject({ label: 'Example: Good', timed: false });
    for (let i = 0; i < 9; i++) await workspace.send(tab);
    expect(workspace.comparables(tab)).toHaveLength(6);
  });

  it('closes several tabs with one question', async () => {
    const { workspace } = await setup();
    const { tabs } = workspace;
    await workspace.openRequest('c1', 'r2');
    const first = tabs.active!;
    const [second, third] = [tabs.openScratch(), tabs.openScratch()];
    tabs.step(1);
    expect(tabs.activeKey).toBe(first.key);
    tabs.step(-1);
    expect(tabs.activeKey).toBe(third.key);

    const choose = (id: string) => {
      const item = tabMenu(workspace, second).find((item) => 'id' in item && item.id === id);
      if (item?.kind === 'entry') item.onSelect?.();
    };
    choose('close-right');
    await vi.waitFor(() => expect(tabs.all.map(({ key }) => key)).toEqual([first.key, second.key]));
    first.draft.url = 'changed';
    choose('close-others');
    await answer(workspace, true);
    await vi.waitFor(() => expect(tabs.all.map(({ key }) => key)).toEqual([second.key]));
    choose('close-all');
    await vi.waitFor(() => expect(tabs.all).toHaveLength(0));
    tabs.step(1);
    expect(tabs.activeKey).toBeNull();
  });

  it('opens closed requests again', async () => {
    const { api, workspace } = await setup();
    const { tabs } = workspace;
    await workspace.closeTab(tabs.openScratch());
    expect(tabs.canReopen).toBe(false);

    await workspace.openRequest('c1', 'r2');
    await workspace.closeTab(tabs.active!);
    const scratch = tabs.openScratch();
    scratch.draft.url = 'http://localhost/typed';
    await workspace.closeTab(scratch);
    await workspace.reopenTab();
    expect(tabs.active?.draft.url).toBe('http://localhost/typed');
    await workspace.reopenTab();
    expect(tabs.active?.isFor('c1', 'r2')).toBe(true);
    await workspace.reopenTab();
    expect(tabs.all).toHaveLength(2);

    await workspace.closeTab(tabs.active!);
    api.queryAnswers.push({ fail: { key: 'error.x', args: {} } });
    await workspace.reopenTab();
    expect(workspace.collections.error?.key).toBe('error.x');
  });

  it('closes clean tabs without asking', async () => {
    const { workspace } = await setup();
    await workspace.openRequest('c1', 'r2');
    await workspace.closeTab(workspace.tabs.active!);
    expect(workspace.dialogs.current).toBeNull();
    expect(workspace.tabs.tabs).toHaveLength(0);
  });

  it('saves and takes over the collection the backend reports', async () => {
    const { api, workspace } = await setup();
    await workspace.openRequest('c1', 'r2');
    api.answers.push(changed({ ...shop(), name: 'Shop (saved)' }));
    await workspace.save(workspace.tabs.active!);
    expect(workspace.collections.find('c1')?.name).toBe('Shop (saved)');

    api.answers.push({ fail: { key: 'error.store_io', args: {} } });
    await workspace.save(workspace.tabs.active!);
    expect(workspace.collections.find('c1')?.name).toBe('Shop (saved)');
  });

  it('shows why a request could not be opened', async () => {
    const { api, workspace } = await setup();
    api.queryAnswers.push({ fail: { key: 'error.unknown_item', args: {} } });
    await workspace.openRequest('c1', 'gone');
    expect(workspace.collections.error?.key).toBe('error.unknown_item');
  });

  it('restores the collections of the last session', async () => {
    const api = new FakeApi();
    const storage = memoryStorage({ openCollections: JSON.stringify(['C:\\apis\\shop']) });
    const workspace = new Workspace(api, storage);
    api.answers.push(changed(shop()));
    await workspace.restore();
    expect(workspace.collections.collections).toHaveLength(1);
  });

  it('sends saved requests with the chosen environment, scratch ones without', async () => {
    const { api, workspace } = await setup();
    await workspace.send(workspace.tabs.openScratch());
    expect(api.commands.at(-1)).toMatchObject({ type: 'sendRequest', context: null });

    await workspace.openRequest('c1', 'r2');
    const tab = workspace.tabs.active!;
    expect(workspace.collectionOf(tab)?.name).toBe('Shop');
    await workspace.send(tab);
    expect(api.commands.at(-1)).toMatchObject({
      context: { collectionId: 'c1', requestId: 'r2', environmentId: null },
    });

    workspace.environments.choose('c1', 'e1');
    await workspace.send(tab);
    expect(api.commands.at(-1)).toMatchObject({
      context: { collectionId: 'c1', requestId: 'r2', environmentId: 'e1' },
    });
  });

  it('previews the variables a sub-environment takes over', async () => {
    const { workspace } = await setup();
    const tree = shop();
    tree.environments.push({
      id: 'e2',
      name: 'Customer',
      parentId: 'e1',
      color: null,
      variables: [{ name: 'user', value: 'carl', enabled: true, secret: false }],
      readOnly: false,
    });
    workspace.collections.apply(tree);
    await workspace.openRequest('c1', 'r2');
    const tab = workspace.tabs.active!;
    workspace.environments.choose('c1', 'e2');
    expect(workspace.variablesFor(tab).get('user')).toBe('carl');
    expect(workspace.variablesFor(tab).get('baseUrl')).toBe('http://localhost:8080');
    expect(workspace.variableInfo(tab).get('baseUrl')).toMatchObject({
      source: 'environment',
      where: 'Dev',
    });
    await workspace.send(tab);
    expect(tab.environment).toBe('Dev / Customer');
  });

  it('knows the variables of the page of a collection or folder, as typed', async () => {
    const { api, workspace } = await setup();
    const own = (value: string) => [{ name: 'host', value, enabled: true, secret: false }];

    workspace.defaults.open('c1', 'c1');
    workspace.tabs.page!.draft.variables = own('typed');
    let info = workspace.pageVariableInfo(workspace.tabs.page!);
    expect(info.get('host')).toEqual({ value: 'typed', source: 'collection' });
    expect(info.has('$uuid')).toBe(true);

    workspace.defaults.open('c1', 'f1');
    const page = workspace.tabs.page!;
    page.draft.variables = own('stronger');
    info = workspace.pageVariableInfo(page);
    expect(info.get('host')).toEqual({ value: 'stronger', source: 'folder', where: page.name });

    await workspace.explainVariables();
    expect(api.opened).toEqual(['variables']);
    api.openPage = () => Promise.reject(new Error('no browser'));
    await workspace.explainVariables();
    expect(workspace.collections.error).not.toBeNull();
  });

  it('creates an environment, chooses it and opens it in the editor', async () => {
    const { api, workspace } = await setup();
    const created = shop();
    created.environments.push({
      id: 'e2',
      name: 'Prod',
      parentId: null,
      color: null,
      variables: [],
      readOnly: false,
    });

    const creating = workspace.newEnvironment('c1');
    api.answers.push(changed(created, 'e2'));
    await answer(workspace, 'Prod');
    await creating;
    expect(api.commands.at(-1)).toEqual({
      type: 'createEnvironment',
      collectionId: 'c1',
      name: 'Prod',
      parentId: null,
    });
    expect(workspace.environments.of(workspace.collections.find('c1'))?.name).toBe('Prod');
    expect(workspace.editing?.draft.name).toBe('Prod');

    const cancelled = workspace.newEnvironment('c1');
    await answer(workspace, null);
    await cancelled;
    expect(api.commands).toHaveLength(1);
  });

  it('saves an edited copy and keeps the editor open on failure', async () => {
    const { api, workspace } = await setup();
    workspace.editEnvironment('c1', 'missing');
    expect(workspace.editing).toBeNull();

    workspace.editEnvironment('c1', 'e1');
    workspace.editing!.draft.variables.push({
      name: 'apiKey',
      value: 't',
      enabled: true,
      secret: true,
    });
    expect(workspace.collections.find('c1')?.environments[0]?.variables).toHaveLength(2);

    api.answers.push({ fail: { key: 'error.write_failed', args: {} } });
    await workspace.saveEnvironment();
    expect(workspace.editing).not.toBeNull();
    expect(workspace.collections.error?.key).toBe('error.write_failed');

    api.answers.push(changed(shop()));
    await workspace.saveEnvironment();
    expect(api.commands.at(-1)).toMatchObject({
      type: 'saveEnvironment',
      collectionId: 'c1',
      environment: {
        id: 'e1',
        variables: [{ name: 'baseUrl' }, { name: 'token' }, { name: 'apiKey', secret: true }],
      },
    });
    expect(workspace.editing).toBeNull();
    await workspace.saveEnvironment();
    expect(api.commands).toHaveLength(2);
  });

  it('deletes the edited environment after asking and forgets the choice', async () => {
    const { api, workspace } = await setup();
    await workspace.deleteEnvironment();
    workspace.environments.choose('c1', 'e1');
    workspace.editEnvironment('c1', 'e1');

    const declined = workspace.deleteEnvironment();
    await answer(workspace, false);
    await declined;
    expect(api.commands).toHaveLength(0);

    const deleting = workspace.deleteEnvironment();
    const dialog = await openDialog(workspace);
    expect(dialog).toMatchObject({
      message: { key: 'dialog.delete_environment', args: { name: 'Dev' } },
    });
    api.answers.push(changed({ ...shop(), environments: [] }));
    if (dialog.kind === 'confirm') dialog.answer(true);
    await deleting;
    expect(api.commands.at(-1)).toEqual({ type: 'deleteItem', collectionId: 'c1', itemId: 'e1' });
    expect(workspace.editing).toBeNull();
    expect(workspace.environments.of(shop())).toBeNull();
  });

  it('reads collections once more if asked while reading them', async () => {
    const api = new FakeApi();
    const workspace = new Workspace(api, null);
    workspace.collections.apply(shop());
    api.answers.push(changed(shop()), changed({ ...shop(), name: 'Repaired' }));
    const first = workspace.reloadCollections();
    void workspace.reloadCollections();
    void workspace.reloadCollections();
    await first;
    expect(api.commands).toHaveLength(2);
    expect(workspace.collections.find('c1')?.name).toBe('Repaired');
  });
});
