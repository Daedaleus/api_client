import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import { passed } from '../../lib/workspace/runner.svelte';
import { Workspace } from '../../lib/workspace/workspace.svelte';
import { FakeApi, OK, memoryStorage, shop } from '../../test/fake-api';
import type { RunResult } from '../../lib/types';
import RunArea from './RunArea.svelte';

const login: RunResult = {
  iteration: 1,
  path: ['Auth', 'Login'],
  method: 'POST',
  outcome: { kind: 'response', status: 201, elapsedMs: 12 },
  tests: [{ name: 'created', passed: true, message: null }],
};
const health: RunResult = {
  iteration: 1,
  path: ['Health'],
  method: 'GET',
  outcome: { kind: 'response', status: 503, elapsedMs: 4 },
  tests: [],
};

async function setup() {
  const api = new FakeApi();
  // The collection's chosen environment is preselected.
  const storage = memoryStorage({ activeEnvironments: JSON.stringify({ c1: 'e1' }) });
  const workspace = new Workspace(api, storage);
  workspace.collections.apply(shop());
  await workspace.connect();
  render(RunArea, { workspace });
  return { api, workspace };
}

function progress(api: FakeApi, collectionRunId: number, runId: number, result: RunResult) {
  api.handler?.({
    type: 'collectionRunProgress',
    collectionRunId,
    runId,
    requestId: `r${runId}`,
    result,
    outcome: OK,
  });
}

describe('RunArea', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('changes the collection if there are several', async () => {
    const { workspace } = await setup();
    workspace.openRunner('c1', 'c1', 'Shop');
    await screen.findByRole('heading', { name: 'Run “Shop”' });
    expect(screen.queryByRole('combobox', { name: 'Switch collection' })).toBeNull();
    workspace.collections.apply({ ...shop(), id: 'c2', name: 'Bank' });
    const picker = await screen.findByRole('combobox', { name: 'Switch collection' });
    await userEvent.selectOptions(picker, 'Bank');
    expect(await screen.findByRole('heading', { name: 'Run “Bank”' })).toBeInTheDocument();
    expect(workspace.navigation.current?.id).toBe('c2');
  });

  it('runs with the settings, shows results as they come and can stop', async () => {
    const { api, workspace } = await setup();
    workspace.openRunner('c1', 'c1', 'Shop');
    expect(await screen.findByRole('heading', { name: 'Run “Shop”' })).toBeInTheDocument();
    expect(workspace.navigation.area).toBe('runs');
    await userEvent.type(screen.getByLabelText('Iterations (empty: one per data row)'), '2');
    const delay = screen.getByLabelText('Pause between requests (ms)');
    await userEvent.clear(delay);
    await userEvent.type(delay, '5');
    await userEvent.click(screen.getByLabelText('Stop at the first failure'));
    api.answers.push({ type: 'collectionRunStarted', collectionRunId: 7, total: 4 });
    await userEvent.click(screen.getByRole('button', { name: 'Run' }));
    expect(api.commands.at(-1)).toEqual({
      type: 'startCollectionRun',
      collectionId: 'c1',
      settings: {
        itemId: 'c1',
        environmentId: 'e1',
        iterations: 2,
        dataFile: null,
        delayMs: 5,
        stopOnFailure: true,
        allowErrorStatus: false,
        checkSchema: false,
      },
    });

    progress(api, 7, 8, login);
    progress(api, 7, 9, { ...health, iteration: 2 });
    // Results of another run are not this one's.
    progress(api, 99, 100, login);
    const status = await screen.findByRole('status');
    expect(status).toHaveTextContent('2 of 4 · 1 passed, 1 failed');
    const table = screen.getByRole('table', { name: 'Results' });
    expect(within(table).getAllByRole('columnheader')).toHaveLength(3);
    const rows = within(table).getAllByRole('row');
    expect(rows[1]).toHaveTextContent(/Auth \/ Login✓ 201 12 ms\s*waiting/);
    expect(rows[2]).toHaveTextContent(/Health\s*waiting\s*✗ 503 4 ms/);
    expect(delay).toBeDisabled();

    api.answers.push({ type: 'collectionRunCancelled' });
    await userEvent.click(screen.getByRole('button', { name: 'Stop' }));
    expect(api.commands.at(-1)).toEqual({ type: 'cancelCollectionRun', collectionRunId: 7 });
    api.handler?.({ type: 'collectionRunFinished', collectionRunId: 7, stopped: 'cancelled' });
    expect(await screen.findByText(/Stopped\.$/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Run' })).toBeEnabled();
  });

  it('opens a result with its response and keeps the results for the same target', async () => {
    const { api, workspace } = await setup();
    workspace.openRunner('c1', 'f1', 'Auth');
    api.answers.push({ type: 'collectionRunStarted', collectionRunId: 3, total: 1 });
    await userEvent.click(await screen.findByRole('button', { name: 'Run' }));
    progress(api, 3, 4, login);
    api.handler?.({ type: 'collectionRunFinished', collectionRunId: 3, stopped: 'failure' });
    expect(await screen.findByText(/Stopped after the first failure\./)).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: /201 12 ms/ }));
    expect(screen.getByRole('region', { name: 'Chosen result' })).toHaveTextContent('✓ created');
    await userEvent.click(screen.getByRole('button', { name: 'Open response' }));
    expect(workspace.navigation.area).toBe('requests');
    const tab = workspace.tabs.active!;
    expect(tab.saved).toEqual({ collectionId: 'c1', requestId: 'r4' });
    expect(tab.outcome).toEqual(OK);
    expect(tab.outcomeRun).toBe(4);

    workspace.openRunner('c1', 'f1', 'Auth');
    expect(await screen.findByRole('table')).toBeInTheDocument();
    workspace.openRunner('c1', 'c1', 'Shop');
    await waitFor(() => expect(screen.queryByRole('table')).not.toBeInTheDocument());
  });

  it('repeats a single result with the data of its iteration', async () => {
    const { api, workspace } = await setup();
    workspace.openRunner('c1', 'c1', 'Shop');
    workspace.runner.form.dataFile = 'users.csv';
    api.answers.push({ type: 'collectionRunStarted', collectionRunId: 3, total: 2 });
    await userEvent.click(await screen.findByRole('button', { name: 'Run' }));
    progress(api, 3, 4, health);
    progress(api, 3, 5, { ...health, iteration: 2 });
    api.handler?.({ type: 'collectionRunFinished', collectionRunId: 3, stopped: 'failure' });
    await userEvent.click((await screen.findAllByRole('button', { name: /503/ }))[1]!);
    expect(screen.getByText('This request has no tests.')).toBeInTheDocument();

    api.answers.push({ type: 'collectionRunStarted', collectionRunId: 6, total: 1 });
    await userEvent.click(screen.getByRole('button', { name: 'Repeat only this one' }));
    expect(api.commands.at(-1)).toMatchObject({
      settings: { itemId: 'r5', dataFile: 'users.csv', environmentId: 'e1', onlyIteration: 2 },
    });
    progress(api, 6, 7, {
      ...health,
      iteration: 2,
      outcome: { kind: 'failed', error: { key: 'error.timeout', args: {} } },
    });
    api.handler?.({ type: 'collectionRunFinished', collectionRunId: 6, stopped: null });
    // It takes the place of the old result; the run stays as it was.
    expect(await screen.findByRole('button', { name: '✗ no response' })).toBeInTheDocument();
    expect(screen.getAllByRole('button', { name: /✗/ })).toHaveLength(2);
    expect(screen.getByRole('status')).toHaveTextContent('Stopped after the first failure.');
    expect(workspace.runner.selectedRun).toBe(7);
  });

  it('checks the numbers, picks a data file and shows errors', async () => {
    const { api, workspace } = await setup();
    workspace.openRunner('c1', 'c1', 'Shop');
    const iterations = await screen.findByLabelText('Iterations (empty: one per data row)');
    await userEvent.type(iterations, '0');
    await userEvent.click(screen.getByRole('button', { name: 'Run' }));
    expect(screen.getByRole('alert')).toHaveTextContent('Iterations: a whole number from 1');
    await userEvent.clear(iterations);
    await userEvent.type(screen.getByLabelText('Pause between requests (ms)'), 'x');
    await userEvent.click(screen.getByRole('button', { name: 'Run' }));
    expect(screen.getByRole('alert')).toHaveTextContent('Pause: a whole number');
    expect(api.commands).toHaveLength(0);
    await userEvent.clear(screen.getByLabelText('Pause between requests (ms)'));

    api.file = 'C:\\data\\users.csv';
    await userEvent.click(screen.getByRole('button', { name: 'Choose …' }));
    expect(api.picks.at(-1)?.options?.filters).toEqual([
      { name: 'Data files', extensions: ['csv', 'json'] },
    ]);
    expect(screen.getByText('C:\\data\\users.csv')).toBeInTheDocument();
    api.answers.push({ fail: { key: 'error.data_file_invalid', args: { detail: 'not rows' } } });
    await userEvent.click(screen.getByRole('button', { name: 'Run' }));
    expect(api.commands.at(-1)).toMatchObject({
      settings: { dataFile: 'C:\\data\\users.csv', iterations: null, delayMs: 0 },
    });
    expect(screen.getByRole('alert')).toHaveTextContent('The data file cannot be read: not rows');
    await userEvent.click(screen.getByRole('button', { name: 'Remove' }));
    expect(screen.getByText('None')).toBeInTheDocument();
  });

  it('counts error statuses as passed only when asked', () => {
    expect(passed(login, false)).toBe(true);
    expect(passed(health, false)).toBe(false);
    expect(passed(health, true)).toBe(true);
    const failedTest = { ...login, tests: [{ name: 't', passed: false, message: 'no' }] };
    expect(passed(failedTest, true)).toBe(false);
    const noResponse: RunResult = {
      ...login,
      outcome: { kind: 'failed', error: { key: 'error.timeout', args: {} } },
    };
    expect(passed(noResponse, true)).toBe(false);
  });
});
