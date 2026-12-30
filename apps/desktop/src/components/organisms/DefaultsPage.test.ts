import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import { Workspace } from '../../lib/workspace/workspace.svelte';
import { FakeApi, changed, shop } from '../../test/fake-api';
import DefaultsPage from './DefaultsPage.svelte';

function setup(itemId: string) {
  const api = new FakeApi();
  const workspace = new Workspace(api, null);
  workspace.collections.apply(shop());
  workspace.defaults.open('c1', itemId);
  const page = workspace.tabs.page!;
  render(DefaultsPage, { page, onsave: () => void workspace.defaults.save(page) });
  return { api, workspace, page };
}

describe('DefaultsPage', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('edits and saves the collection variables', async () => {
    const { api, page } = setup('c1');
    expect(screen.getByRole('heading')).toHaveTextContent('Shop');
    expect(screen.getByText(/every request of the collection/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Add variable' }));
    await userEvent.type(screen.getByLabelText('Variable name'), 'host');

    api.answers.push({ fail: { key: 'error.store_read_only', args: { path: 'x' } } });
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByRole('alert')).toBeInTheDocument();

    api.answers.push(changed(shop()));
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await vi.waitFor(() => expect(page.dirty).toBe(false));
    expect(api.commands.at(-1)).toMatchObject({ itemId: 'c1', variables: [{ name: 'host' }] });
  });

  it('explains folder variables; there is nothing to save without changes', () => {
    setup('f1');
    expect(screen.getByText('Folder')).toBeInTheDocument();
    expect(screen.getByText(/every request in this folder/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
  });

  it('edits the scripts of a folder', async () => {
    const { api, page } = setup('f1');
    await userEvent.click(screen.getByRole('tab', { name: 'Scripts' }));
    expect(screen.getByText(/from the outside in/)).toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'Before the request' })).toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'After the response' })).toBeInTheDocument();
    page.draft.scripts.postResponse = 'log(res.status);';

    api.answers.push(changed(shop()));
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await vi.waitFor(() => expect(page.dirty).toBe(false));
    expect(api.commands.at(-1)).toMatchObject({
      itemId: 'f1',
      scripts: { preRequest: '', postResponse: 'log(res.status);' },
    });
  });

  it('switches the certificate check of the collection', async () => {
    const { api, page } = setup('c1');
    await userEvent.click(screen.getByRole('tab', { name: 'Settings' }));
    const field = screen.getByLabelText('Check TLS certificate');
    expect([...(field as HTMLSelectElement).options].map((option) => option.text)).toEqual([
      'Yes',
      'No – accept any certificate',
    ]);
    await userEvent.selectOptions(field, 'off');
    api.answers.push(changed(shop()));
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await vi.waitFor(() => expect(page.dirty).toBe(false));
    expect(api.commands.at(-1)).toMatchObject({ certificateCheck: 'off' });
  });

  it('edits the auth; the collection has nothing to inherit from', async () => {
    const { api, page } = setup('c1');
    await userEvent.click(screen.getByRole('tab', { name: 'Auth' }));
    const kind = screen.getByLabelText('Type');
    expect([...(kind as HTMLSelectElement).options].map((option) => option.text)).toEqual([
      'None',
      'Basic',
      'Bearer token',
      'API key',
      'Digest',
      'OAuth 2',
      'AWS Signature v4',
    ]);
    await userEvent.selectOptions(kind, 'Bearer token');
    await userEvent.type(screen.getByLabelText('Token'), 'abc');
    expect(screen.getByRole('status')).toHaveTextContent('plain text');
    api.answers.push(changed(shop()));
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await vi.waitFor(() => expect(page.dirty).toBe(false));
    expect(api.commands.at(-1)).toMatchObject({ auth: { kind: 'bearer', token: 'abc' } });
  });
});
