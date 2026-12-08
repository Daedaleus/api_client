import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import { passed } from '../../lib/workspace/runner.svelte';
import { Workspace } from '../../lib/workspace/workspace.svelte';
import { FakeApi, OK, memoryStorage, shop } from '../../test/fake-api';
import type { RunResult } from '../../lib/types';
import RunnerDialog from './RunnerDialog.svelte';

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
  render(RunnerDialog, { runner: workspace.runner });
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

describe('RunnerDialog', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('runs with the settings, shows results as they come and can stop', async () => {
    const { api, workspace } = await setup();
    workspace.openRunner('c1', 'c1', 'Shop');
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('Run “Shop”');
    expect(screen.getByLabelText('Environment')).toHaveValue('e1');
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
      },
    });

    progress(api, 7, 8, login);
    progress(api, 7, 9, { ...health, iteration: 2 });
    // Results of another run are not this one's.
    progress(api, 99, 100, login);
    const status = await screen.findByRole('status');
    expect(status).toHaveTextContent('2 of 4 · 1 passed, 1 failed');
    const rows = within(screen.getByRole('list', { name: 'Results' })).getAllByRole('button');
    expect(rows).toHaveLength(2);
    expect(rows[0]).toHaveTextContent('✓ Iteration 1 POST Auth / Login 201 12 ms 1/1 tests');
    expect(rows[1]).toHaveTextContent('✗ Iteration 2 GET Health 503 4 ms');
    expect(screen.getByLabelText('Environment')).toBeDisabled();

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

    await userEvent.click(
      screen.getByRole('button', { name: 'Open Auth / Login with this response' }),
    );
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    const tab = workspace.tabs.active!;
    expect(tab.saved).toEqual({ collectionId: 'c1', requestId: 'r4' });
    expect(tab.outcome).toEqual(OK);
    expect(tab.outcomeRun).toBe(4);

    workspace.openRunner('c1', 'f1', 'Auth');
    expect(await screen.findAllByRole('button', { name: /^Open/ })).toHaveLength(1);
    workspace.runner.close();
    workspace.openRunner('c1', 'c1', 'Shop');
    await screen.findByRole('dialog');
    expect(screen.queryAllByRole('button', { name: /^Open/ })).toHaveLength(0);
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

    screen.getByLabelText('Environment').focus();
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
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
