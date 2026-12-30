import { describe, expect, it } from 'vitest';

import { FakeApi, OK, draft, memoryStorage, shop } from '../../test/fake-api';
import type { CollectionView, VariableDraft } from '../types';
import { Workspace } from './workspace.svelte';

const row = (name: string, value: string): VariableDraft => ({
  name,
  value,
  enabled: true,
  secret: false,
});

/** Shop with variables on the collection and on the folder Auth. */
function layered(): CollectionView {
  const collection = shop();
  collection.variables = [row('host', 'collection'), row('a', '1')];
  const auth = collection.items[0]!;
  if (auth.kind === 'folder') auth.variables = [row('host', 'folder')];
  return collection;
}

function setup(collection = layered()) {
  const api = new FakeApi();
  const workspace = new Workspace(api, memoryStorage());
  workspace.collections.apply(collection);
  return { api, workspace };
}

describe('variables and auth in the workspace', () => {
  it('previews with collection, environment, folders and the request, stronger winning', async () => {
    const { api, workspace } = setup();
    api.queryAnswers.push({
      type: 'request',
      request: draft('r1', 'Login', { variables: [row('a', 'own')] }),
    });
    await workspace.openRequest('c1', 'r1');
    const tab = workspace.tabs.active!;
    workspace.environments.choose('c1', 'e1');
    expect(Object.fromEntries(workspace.variablesFor(tab))).toMatchObject({
      host: 'folder',
      a: 'own',
      baseUrl: 'http://localhost:8080',
    });

    await workspace.send(tab);
    expect(api.commands.at(-1)).toMatchObject({
      type: 'sendRequest',
      variables: [row('a', 'own')],
      auth: { kind: 'inherit' },
      context: { collectionId: 'c1', requestId: 'r1', environmentId: 'e1' },
    });
    workspace.environments.choose('c1', null);
    await workspace.send(tab);
    expect(api.commands.at(-1)).toMatchObject({ context: { environmentId: null } });
    api.emit(1, OK);
  });

  it('scratch tabs only use their own variables', async () => {
    const { api, workspace } = setup();
    const tab = workspace.tabs.openScratch();
    tab.draft.variables = [row('host', 'own')];
    expect(Object.fromEntries(workspace.variablesFor(tab))).toEqual({ host: 'own' });
    await workspace.send(tab);
    expect(api.commands.at(-1)).toMatchObject({ context: null });
  });

  it('edits the variables of the collection and of folders', async () => {
    const { api, workspace } = setup();
    const { defaults, tabs } = workspace;
    defaults.open('c1', 'missing');
    defaults.open('other', 'c1');
    expect(tabs.page).toBeNull();

    defaults.open('c1', 'c1');
    expect(tabs.page).toMatchObject({ name: 'Shop', isCollection: true, dirty: false });
    defaults.open('c1', 'f1');
    const page = tabs.page!;
    expect(page).toMatchObject({ name: 'Auth', isCollection: false });
    expect(page.draft.variables).toEqual([row('host', 'folder')]);
    page.draft.variables.push(row('v', '2'), { ...row('key', 's3cret'), secret: true });
    page.draft.auth = { kind: 'bearer', token: '{{token}}' };
    page.draft.scripts.preRequest = "req.setHeader('X-Team', 'a');";
    page.draft.transport = { redirects: 'stop', timeoutSeconds: 10, cookies: 'inherit' };
    page.draft.docs = 'All about signing in.';
    expect(page.dirty).toBe(true);
    expect(workspace.collections.find('c1')?.items[0]).toMatchObject({
      variables: [row('host', 'folder')],
    });

    api.answers.push({ fail: { key: 'error.store_read_only', args: { path: 'x' } } });
    await defaults.save(page);
    expect(page.dirty).toBe(true);
    expect(page.error?.key).toBe('error.store_read_only');

    api.answers.push({ type: 'runStarted', runId: 1 });
    await defaults.save(page);
    expect(page.error?.args.detail).toBe('unexpected answer runStarted');

    const saving = defaults.save(page);
    // A second click while it is saved does nothing.
    await defaults.save(page);
    api.answers.length = 0;
    await saving;
    expect(api.commands.at(-1)).toEqual({
      type: 'saveDefaults',
      collectionId: 'c1',
      itemId: 'f1',
      variables: [row('host', 'folder'), row('v', '2'), { ...row('key', 's3cret'), secret: true }],
      auth: { kind: 'bearer', token: '{{token}}' },
      certificateCheck: 'inherit',
      scripts: { preRequest: "req.setHeader('X-Team', 'a');", postResponse: '' },
      transport: { redirects: 'stop', timeoutSeconds: 10, cookies: 'inherit' },
      docs: 'All about signing in.',
    });
  });

  it('a saved page only shows that there is a secret', () => {
    const { workspace } = setup();
    workspace.defaults.open('c1', 'f1');
    const page = workspace.tabs.page!;
    page.draft.variables = [{ ...row('key', 's3cret'), secret: true }];
    const sent = JSON.parse(JSON.stringify(page.draft)) as typeof page.draft;
    page.markSaved(sent);
    expect(page.draft.variables[0]?.value).toBe('');
    expect(page.dirty).toBe(false);

    // Typed while it was saved: stays as a change.
    page.draft.variables[0]!.value = 'newer';
    page.markSaved(sent);
    expect(page.draft.variables[0]?.value).toBe('newer');
    expect(page.dirty).toBe(true);
  });

  it('pages follow the collection, keeping what the user edits', () => {
    const { workspace } = setup();
    const { collections, defaults, tabs } = workspace;
    defaults.open('c1', 'f1');
    const page = tabs.page!;
    page.draft.docs = 'mine';
    const next = layered();
    Object.assign(next.items[0]!, { name: 'Sign in', docs: 'theirs', variables: [row('a', '1')] });
    collections.apply(next);
    expect(page.name).toBe('Sign in');
    expect(page.draft).toMatchObject({ docs: 'mine', variables: [row('a', '1')] });

    // Its folder is gone: only a page without changes goes too.
    collections.apply({ ...next, items: [] });
    expect(tabs.pages).toHaveLength(1);
    collections.apply(next);
    page.draft.docs = 'theirs';
    collections.apply({ ...next, items: [] });
    expect(tabs.all).toEqual([]);
  });

  it('a page opens once, counts as the tab in front and closes with its collection', async () => {
    const { workspace } = setup();
    const { defaults, tabs } = workspace;
    defaults.open('c1', 'c1');
    defaults.open('c1', 'f1');
    defaults.open('c1', 'c1');
    expect(tabs.pages).toHaveLength(2);
    expect(tabs.page?.place.itemId).toBe('c1');
    expect(tabs.active).toBeNull();
    expect(tabs.collectionId).toBe('c1');

    tabs.page!.draft.docs = 'x';
    const closing = workspace.closeCollection('c1');
    expect(workspace.dialogs.current).not.toBeNull();
    const { current } = workspace.dialogs;
    if (current?.kind === 'confirm') current.answer(true);
    await closing;
    expect(tabs.all).toEqual([]);
  });

  it('works out whether certificates are checked, as when sending', async () => {
    const collection = layered();
    const auth = collection.items[0]!;
    if (auth.kind === 'folder') auth.certificateCheck = 'off';
    const { workspace } = setup(collection);
    const scratch = workspace.tabs.openScratch();
    expect(workspace.checksCertificates(scratch)).toBe(true);
    scratch.draft.certificateCheck = 'off';
    expect(workspace.checksCertificates(scratch)).toBe(false);

    await workspace.openRequest('c1', 'r1');
    const login = workspace.tabs.active!;
    expect(workspace.checksCertificates(login)).toBe(false);
    login.draft.certificateCheck = 'on';
    expect(workspace.checksCertificates(login)).toBe(true);

    await workspace.openRequest('c1', 'r2');
    expect(workspace.checksCertificates(workspace.tabs.active!)).toBe(true);
  });
});
