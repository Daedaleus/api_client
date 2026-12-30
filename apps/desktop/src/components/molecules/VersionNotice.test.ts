import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import { VersionCheck } from '../../lib/workspace/version-check.svelte';
import { FakeApi } from '../../test/fake-api';
import AboutSection from './AboutSection.svelte';
import VersionNotice from './VersionNotice.svelte';

async function setup() {
  const api = new FakeApi();
  api.newestVersion = '0.5.0';
  const version = new VersionCheck(api, null);
  await version.start();
  return { api, version };
}

describe('VersionNotice', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('leads to the new version and can be closed', async () => {
    const { api, version } = await setup();
    render(VersionNotice, { version });
    expect(screen.getByRole('status')).toHaveTextContent('Version 0.5.0 is available.');
    await userEvent.click(screen.getByRole('button', { name: 'View' }));
    expect(api.opened).toEqual(['latestRelease']);

    api.openPage = () => Promise.reject({ key: 'error.open_page', args: { detail: 'no browser' } });
    await userEvent.click(screen.getByRole('button', { name: 'View' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('no browser');
    await userEvent.click(screen.getByRole('button', { name: 'Close this hint' }));
    expect(screen.queryByRole('status')).toBeNull();
  });
});

describe('AboutSection', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('shows the version, opens pages and switches the check off', async () => {
    const { api, version } = await setup();
    render(AboutSection, { version });
    expect(screen.getByText('CDog 0.4.0')).toBeInTheDocument();
    expect(screen.getByRole('status')).toHaveTextContent('Version 0.5.0 is available.');
    await userEvent.click(screen.getByRole('button', { name: 'Manual' }));
    await userEvent.click(screen.getByRole('button', { name: 'Source code on GitHub' }));
    expect(api.opened).toEqual(['manual', 'repository']);

    await userEvent.click(screen.getByRole('checkbox', { name: /new version/ }));
    expect(version.enabled).toBe(false);
    expect(screen.getByRole('status').textContent).toBe('');

    api.openPage = () => Promise.reject({ key: 'error.open_page', args: { detail: 'no browser' } });
    await userEvent.click(screen.getByRole('button', { name: 'License' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('no browser');
  });
});
