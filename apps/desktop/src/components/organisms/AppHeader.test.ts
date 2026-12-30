import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import { Workspace } from '../../lib/workspace/workspace.svelte';
import { FakeApi, memoryStorage } from '../../test/fake-api';
import AppHeader from './AppHeader.svelte';

function setup() {
  const workspace = new Workspace(new FakeApi(), null);
  render(AppHeader, { workspace });
  return workspace;
}

describe('AppHeader', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('shows the short name and the full one on hover', () => {
    setup();
    expect(screen.getByText('CDog')).toHaveAttribute('title', 'Courierdog');
  });

  it('opens the search', async () => {
    const workspace = setup();
    await userEvent.click(screen.getByRole('button', { name: /Find a request/ }));
    expect(workspace.searching).toBe(true);
  });

  it('chooses the project', async () => {
    const api = new FakeApi();
    const known = JSON.stringify([{ root: 'C:/work', name: 'Work' }]);
    const workspace = new Workspace(api, memoryStorage({ projects: known }));
    render(AppHeader, { workspace });
    const project = { root: 'C:/work', name: 'Work', collections: [], readOnly: false };
    api.answers.push({ type: 'projectChanged', project });
    await userEvent.click(screen.getByRole('button', { name: 'No project' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Work' }));
    expect(await screen.findByRole('button', { name: 'Work' })).toHaveAttribute('title', 'C:/work');
  });
});
