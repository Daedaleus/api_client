import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import DialogHost from '../../components/organisms/DialogHost.svelte';
import { FakeApi, shop } from '../../test/fake-api';
import { i18n } from '../i18n/i18n.svelte';
import type { UserText } from '../types';
import { Workspace } from './workspace.svelte';

const URL = 'https://example.com/openapi.json';

function setup() {
  const api = new FakeApi();
  const workspace = new Workspace(api, null);
  const collection = shop();
  workspace.collections.apply(collection);
  render(DialogHost, { dialogs: workspace.dialogs });
  return { api, workspace, collection };
}

function updated(name: string, notes: UserText[] = []) {
  return { type: 'collectionUpdated' as const, collection: { ...shop(), name }, notes };
}

describe('updating a collection from its source', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('suggests the last address, asks for a login and lists what happened', async () => {
    const { api, workspace, collection } = setup();
    api.queryAnswers.push({ type: 'importSource', url: URL });
    api.answers.push(
      { fail: { key: 'error.import_login', args: { host: 'example.com' } } },
      updated('Shop 2', [
        { key: 'update.added', args: { item: 'Pets' } },
        { key: 'update.kept_body', args: { item: 'Login' } },
      ]),
    );
    const done = workspace.updateFromUrl(collection.id);
    const field = await screen.findByLabelText(
      'Address of the OpenAPI description or Postman collection',
    );
    expect(field).toHaveValue(URL);
    await userEvent.click(screen.getByRole('button', { name: 'OK' }));
    await screen.findByText('example.com asks for a login.');
    await userEvent.type(screen.getByLabelText('Username'), 'alice');
    await userEvent.type(screen.getByLabelText('Password'), 'pw{Enter}');
    expect(await screen.findByText('New: “Pets”')).toBeInTheDocument();
    expect(
      screen.getByText('“Login”: body differs from the source, yours stays'),
    ).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'OK' }));
    await done;
    expect(api.updates).toEqual([
      { collectionId: 'c1', url: URL, login: null },
      { collectionId: 'c1', url: URL, login: { username: 'alice', password: 'pw' } },
    ]);
    expect(workspace.collections.find('c1')?.name).toBe('Shop 2');
  });

  it('updates from a file and says if nothing changed', async () => {
    const { api, workspace, collection } = setup();
    await workspace.updateFromFile(collection.id);
    expect(api.commands).toEqual([]);

    api.file = 'C:\\specs\\shop.yaml';
    api.answers.push(updated('Shop'));
    const done = workspace.updateFromFile(collection.id);
    await screen.findByText('Everything already matches the source.');
    await userEvent.click(screen.getByRole('button', { name: 'OK' }));
    await done;
    expect(api.commands).toEqual([
      { type: 'updateCollection', collectionId: 'c1', file: 'C:\\specs\\shop.yaml' },
    ]);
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
