import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import DialogHost from '../../components/organisms/DialogHost.svelte';
import NavigationRail from '../../components/organisms/NavigationRail.svelte';
import UpdateArea from '../../components/organisms/UpdateArea.svelte';
import { FakeApi, shop } from '../../test/fake-api';
import { i18n } from '../i18n/i18n.svelte';
import type { UpdateNote } from '../types';
import { Workspace } from './workspace.svelte';

const URL = 'https://example.com/openapi.json';

const note = (values: Partial<UpdateNote>): UpdateNote => ({
  kind: 'added',
  item: 'Login',
  method: 'POST',
  requestId: null,
  field: null,
  mine: null,
  theirs: null,
  ...values,
});

const BODY = note({
  kind: 'conflict',
  requestId: 'r1',
  field: 'body',
  mine: '{"tea": "Sencha"}',
  theirs: '{"tea": "string"}',
});

function setup() {
  const api = new FakeApi();
  const workspace = new Workspace(api, null);
  const collection = shop();
  workspace.collections.apply(collection);
  render(DialogHost, { dialogs: workspace.dialogs });
  render(NavigationRail, { workspace });
  render(UpdateArea, { update: workspace.sourceUpdate });
  return { api, workspace, collection };
}

const checked = (...notes: UpdateNote[]) => ({ type: 'updateChecked' as const, notes });
const updated = (name: string) => ({
  type: 'collectionUpdated' as const,
  collection: { ...shop(), name },
});
const button = (name: string) => screen.getByRole('button', { name });

/** Compares the collection with a file that gives `notes`. */
async function compare(...notes: UpdateNote[]) {
  const all = setup();
  all.api.file = 'C:\\specs\\shop.yaml';
  all.api.answers.push(checked(...notes));
  await all.workspace.updateFromFile(all.collection.id);
  return all;
}

describe('updating a collection from its source', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('suggests the last address, asks for a login and shows what would change', async () => {
    const { api, workspace, collection } = setup();
    api.queryAnswers.push({ type: 'importSource', url: URL });
    api.answers.push(
      { fail: { key: 'error.import_login', args: { host: 'example.com' } } },
      checked(
        note({ item: 'Pets', method: 'GET' }),
        note({ kind: 'variableAdded', item: 'tenant', method: null }),
        note({ kind: 'changed', requestId: 'r1', field: 'docs', mine: '', theirs: 'Signs in.' }),
        note({ kind: 'gone', item: 'Health', requestId: 'r2' }),
      ),
    );
    const done = workspace.updateFromUrl(collection.id);
    const field = await screen.findByLabelText(
      'Address of the OpenAPI or WSDL description or Postman collection',
    );
    expect(field).toHaveValue(URL);
    await userEvent.clear(field);
    await userEvent.type(field, 'https://bob:pw@example.com/openapi.json');
    await userEvent.click(button('OK'));
    await screen.findByText('example.com asks for a login.');
    await userEvent.type(screen.getByLabelText('Username'), 'alice');
    await userEvent.type(screen.getByLabelText('Password'), 'pw{Enter}');
    await done;
    expect(api.updates.map(({ login }) => login)).toEqual([
      null,
      { username: 'alice', password: 'pw', remember: false },
    ]);

    expect(workspace.navigation.area).toBe('update');
    expect(screen.getByText(URL)).toBeInTheDocument();
    expect(screen.queryByText('Needs your decision')).toBeNull();
    for (const text of ['Pets', 'tenant', 'new variable', 'Signs in.', '(empty)', 'Health']) {
      expect(screen.getByText(text)).toBeInTheDocument();
    }
    expect(api.commands).toEqual([]);

    api.answers.push(updated('Shop 2'));
    await userEvent.click(button('Take over changes (3)'));
    expect(api.commands).toEqual([{ type: 'applyUpdate', collectionId: 'c1', taken: [] }]);
    expect(workspace.collections.find('c1')?.name).toBe('Shop 2');
    expect(workspace.navigation.area).toBe('requests');
    expect(screen.queryByText('Pets')).toBeNull();
  });

  it('keeps the version of the user unless they take the one of the source', async () => {
    const { api } = await compare(BODY, { ...BODY, field: 'docs', mine: 'Mine', theirs: '' });
    expect(screen.getByText('{"tea": "Sencha"}')).toBeInTheDocument();
    expect(screen.getByText('{"tea": "string"}')).toBeInTheDocument();
    expect(button('Leave everything as it is')).toBeEnabled();
    const body = within(screen.getByRole('group', { name: 'Login: Body' }));
    expect(body.getByRole('radio', { name: 'Keep mine' })).toBeChecked();
    await userEvent.click(body.getByRole('radio', { name: 'Take the source’s' }));
    api.answers.push(updated('Shop'));
    await userEvent.click(button('Take over changes (1)'));
    expect(api.commands.at(-1)).toEqual({
      type: 'applyUpdate',
      collectionId: 'c1',
      taken: [{ requestId: 'r1', field: 'body' }],
    });
  });

  it('stays open if it cannot be written, and is found again in the rail', async () => {
    const { api, workspace } = await compare(BODY);
    api.answers.push({ fail: { key: 'error.no_update', args: {} } });
    await userEvent.click(button('Leave everything as it is'));
    expect(await screen.findByRole('alert')).toHaveTextContent('out of date');

    workspace.tabs.openScratch();
    expect(workspace.navigation.area).toBe('requests');
    await userEvent.click(button('Update'));
    expect(workspace.navigation.area).toBe('update');

    await userEvent.click(button('Cancel'));
    expect(workspace.navigation.area).toBe('requests');
    expect(screen.queryByRole('button', { name: 'Update' })).toBeNull();
    expect(api.commands).toHaveLength(2);
  });

  it('goes away with its collection', async () => {
    const { workspace, collection } = await compare(BODY);
    await workspace.closeCollection(collection.id);
    expect(workspace.navigation.area).toBe('requests');
    expect(workspace.sourceUpdate.collection).toBeUndefined();
    await workspace.sourceUpdate.apply();
  });

  it('says if nothing changed and remembers the source', async () => {
    const { api, workspace, collection } = setup();
    await workspace.updateFromFile(collection.id);
    expect(api.commands).toEqual([]);

    api.file = 'C:\\specs\\shop.yaml';
    api.answers.push(checked(), updated('Shop'));
    const done = workspace.updateFromFile(collection.id);
    await screen.findByText('Everything already matches the source.');
    await userEvent.click(button('OK'));
    await done;
    expect(api.commands).toEqual([
      { type: 'checkUpdate', collectionId: 'c1', file: 'C:\\specs\\shop.yaml' },
      { type: 'applyUpdate', collectionId: 'c1', taken: [] },
    ]);
    expect(workspace.navigation.area).toBe('requests');
  });

  it('changes nothing when cancelled and reports errors', async () => {
    const { api, workspace, collection } = setup();
    api.queryAnswers.push({ type: 'importSource', url: null });
    const cancelled = workspace.updateFromUrl(collection.id);
    await screen.findByRole('dialog');
    await userEvent.keyboard('{Escape}');
    await cancelled;
    expect(api.updates).toEqual([]);

    api.queryAnswers.push({ fail: { key: 'error.unknown_collection', args: {} } });
    await workspace.updateFromUrl(collection.id);
    expect(workspace.collections.error?.key).toBe('error.unknown_collection');
    await workspace.updateFromUrl('closed');
    await workspace.updateFromFile('closed');
    expect(api.updates).toEqual([]);
  });
});
