import { describe, expect, it } from 'vitest';

import { FakeApi, memoryStorage } from '../../test/fake-api';
import { VersionCheck } from './version-check.svelte';

async function started(api: FakeApi, storage = memoryStorage()) {
  const version = new VersionCheck(api, storage);
  await version.start();
  return version;
}

describe('VersionCheck', () => {
  it('points out a newer version until the hint is closed', async () => {
    const api = new FakeApi();
    const storage = memoryStorage();
    api.newestVersion = '0.5.0';
    const version = await started(api, storage);
    expect(version.version).toBe('0.4.0');
    expect(version.state).toBe('newer');
    expect(version.notice).toBe('0.5.0');

    version.dismiss();
    expect(version.notice).toBeNull();
    expect((await started(api, storage)).notice).toBeNull();
    api.newestVersion = '0.6.0';
    expect((await started(api, storage)).notice).toBe('0.6.0');
  });

  it('says nothing if this is the newest version or nobody answers', async () => {
    const api = new FakeApi();
    const current = await started(api);
    expect(current.state).toBe('current');
    expect(current.notice).toBeNull();

    api.newestVersion = { fail: new Error('offline') };
    const offline = await started(api);
    expect(offline.state).toBe('unknown');
    expect(offline.notice).toBeNull();
  });

  it('asks nobody when switched off', async () => {
    const api = new FakeApi();
    const storage = memoryStorage();
    api.newestVersion = '0.5.0';
    const version = await started(api, storage);
    version.setEnabled(false);
    expect(version.notice).toBeNull();
    expect(api.versionChecks).toBe(1);

    const next = await started(api, storage);
    expect(next.version).toBe('0.4.0');
    expect(api.versionChecks).toBe(1);

    // Switched on again it asks at once; switched off meanwhile it forgets.
    next.setEnabled(true);
    expect(next.state).toBe('checking');
    next.setEnabled(false);
    await new Promise((resolve) => setTimeout(resolve));
    expect(api.versionChecks).toBe(2);
    expect(next.newest).toBeNull();
  });

  it('works without knowing its own version', async () => {
    const api = new FakeApi();
    api.appVersion = () => Promise.reject(new Error('gone'));
    expect((await started(api)).version).toBe('');
  });
});
