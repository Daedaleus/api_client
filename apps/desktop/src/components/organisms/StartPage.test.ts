import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import { Workspace } from '../../lib/workspace/workspace.svelte';
import { FakeApi, changed, draft, memoryStorage, shop } from '../../test/fake-api';
import StartPage from './StartPage.svelte';

function setup(stored: Record<string, string> = {}) {
  const api = new FakeApi();
  const storage = memoryStorage(stored);
  const workspace = new Workspace(api, storage);
  render(StartPage, { workspace });
  const input = screen.getByRole('textbox', { name: 'URL, cURL command or link' });
  return { api, storage, workspace, input };
}

const button = (name: string | RegExp) => screen.getByRole('button', { name });

describe('StartPage', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('turns a URL into a request, or imports it if the user says so', async () => {
    const { api, workspace, input } = setup();
    expect(button('Create request')).toBeDisabled();
    await userEvent.type(input, '{Enter}');
    expect(workspace.tabs.tabs).toHaveLength(0);

    await userEvent.type(input, 'post https://x.example/orders{Enter}');
    expect(workspace.tabs.active?.draft).toMatchObject({
      method: 'POST',
      url: 'https://x.example/orders',
    });
    // Not a plain address: cannot be downloaded.
    expect(screen.queryByRole('button', { name: /Import as/ })).toBeNull();

    await userEvent.clear(input);
    await userEvent.type(input, 'https://x.example/data.json');
    expect(screen.getByRole('status')).toHaveTextContent('Recognised: request');
    api.answers.push({ type: 'collectionImported', collection: shop(), skipped: [] });
    await userEvent.click(button('Import as API description instead'));
    await waitFor(() => expect(workspace.collections.collections).toHaveLength(1));
    expect(workspace.tabs.tabs).toHaveLength(1);
  });

  it('imports a description, or makes a request of it if the user says so', async () => {
    const { api, workspace, input } = setup();
    await userEvent.type(input, 'https://x.example/openapi.json');
    expect(screen.getByRole('status')).toHaveTextContent('link to an API description');
    api.answers.push({ type: 'collectionImported', collection: shop(), skipped: [] });
    await userEvent.click(within(input.closest('form')!).getByRole('button', { name: 'Import' }));
    await waitFor(() => expect(workspace.collections.collections).toHaveLength(1));
    await userEvent.click(button('Create a request instead'));
    expect(workspace.tabs.active?.draft.url).toBe('https://x.example/openapi.json');
  });

  it('opens a cURL command of several lines and tells what is wrong with one', async () => {
    const { api, workspace, input } = setup();
    await userEvent.type(input, 'curl \\{Shift>}{Enter}{/Shift}https://x');
    expect(input).toHaveValue('curl \\\nhttps://x');
    api.queryAnswers.push({ fail: { key: 'error.url_empty', args: {} } });
    await userEvent.keyboard('{Enter}');
    expect(await screen.findByRole('alert')).toBeVisible();
    api.queryAnswers.push({ type: 'parsedCurl', request: draft('', ''), ignored: ['--foo'] });
    await userEvent.click(button('Create request'));
    await waitFor(() => expect(workspace.tabs.tabs).toHaveLength(1));
    expect(api.queries.at(-1)).toEqual({ type: 'parseCurl', text: 'curl \\\nhttps://x' });
    expect(workspace.tabs.active?.notice?.key).toBe('curl.ignored');
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('lists open and recent collections', async () => {
    const recent = [
      { root: 'C:\\apis\\shop', name: 'Shop' },
      { root: 'C:\\apis\\pay', name: 'Payments' },
      { root: 'C:\\apis\\old', name: '' },
    ];
    const { api, storage, workspace } = setup({ recentCollections: JSON.stringify(recent) });
    workspace.collections.apply({ ...shop(), name: 'Shop 2' });
    workspace.collections.apply({
      ...shop(),
      id: 'c9',
      root: 'C:\\t',
      name: 'Try',
      temporary: true,
    });
    const stored = () =>
      (JSON.parse(storage.data.get('recentCollections')!) as { name: string }[]).map(
        ({ name }) => name,
      );
    expect(stored()).toEqual(['Shop 2', 'Payments', '']);
    expect(await screen.findByText('not saved')).toBeVisible();
    expect(screen.getAllByRole('listitem')).toHaveLength(4);

    // An open one is chosen, a closed one is opened and is the last one then.
    await userEvent.click(button(/^Shop 2/));
    expect(workspace.navigation.chosen).toBe('c1');
    api.answers.push(changed({ ...shop(), id: 'c2', root: 'C:\\apis\\pay', name: 'Payments' }));
    await userEvent.click(button(/^Payments/));
    expect(api.commands.at(-1)).toEqual({ type: 'openCollection', path: 'C:\\apis\\pay' });
    await waitFor(() => expect(stored()).toEqual(['Payments', 'Shop 2', '']));
    // Renamed: keeps its place.
    workspace.collections.apply({ ...shop(), name: 'Shop 3' });
    workspace.collections.apply({ ...shop(), name: 'Shop 3' });
    expect(stored()).toEqual(['Payments', 'Shop 3', '']);

    await userEvent.click(button('Take “old” off the list'));
    expect(stored()).toEqual(['Payments', 'Shop 3']);
  });

  it('offers to open, create and import collections', async () => {
    const { api } = setup({ recentCollections: '[{"root": 1}]' });
    expect(screen.getByText('No collection opened yet.')).toBeVisible();
    await userEvent.click(button('Open folder …'));
    await userEvent.click(button('New collection …'));
    await userEvent.click(button(/^OpenAPI/));
    await userEvent.click(button(/^Bruno/));
    // Nothing was chosen in any of the pickers.
    expect(api.commands).toEqual([]);
    expect(api.picks.map(({ kind }) => kind)).toEqual(['folder', 'folder', 'file', 'folder']);
  });

  it('opens the projects the app knows', async () => {
    const known = [{ root: 'C:/work', name: 'Work' }];
    const { api, workspace } = setup({ projects: JSON.stringify(known) });
    const project = { root: 'C:/work', name: 'Work', collections: [], readOnly: false };
    api.answers.push({ type: 'projectChanged', project });
    await userEvent.click(button(/^Work/));
    await waitFor(() => expect(workspace.projects.current?.name).toBe('Work'));
  });
});
