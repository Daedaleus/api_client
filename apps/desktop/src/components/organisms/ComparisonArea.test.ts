import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import type { ExpectedAccessView, RunResult } from '../../lib/types';
import { Workspace } from '../../lib/workspace/workspace.svelte';
import { FakeApi, OK, memoryStorage, shop } from '../../test/fake-api';
import ComparisonArea from './ComparisonArea.svelte';

const NOTHING: ExpectedAccessView = { beforeId: null, statuses: [] };

/** `Shop` with the roles `Dev / Customer` (e2) and `Dev / Guest` (e3). */
function shopWithRoles() {
  const collection = shop();
  const [dev] = collection.environments;
  const role = (id: string, name: string) => ({ ...dev!, id, name, parentId: 'e1', variables: [] });
  collection.environments.push(role('e2', 'Customer'), role('e3', 'Guest'));
  return collection;
}

async function setup(access: ExpectedAccessView = NOTHING, collection = shopWithRoles()) {
  const api = new FakeApi();
  const storage = memoryStorage({ activeEnvironments: JSON.stringify({ c1: 'e2' }) });
  const workspace = new Workspace(api, storage);
  workspace.collections.apply(collection);
  await workspace.connect();
  render(ComparisonArea, { workspace });
  api.queryAnswers.push({ type: 'expectedAccess', access });
  await workspace.openComparison('c1', 'c1', 'Shop');
  return { api, workspace };
}

async function start(api: FakeApi, total: number) {
  api.answers.push({ type: 'collectionRunStarted', collectionRunId: 7, total });
  await userEvent.click(await screen.findByRole('button', { name: 'Compare' }));
}

let nextRun = 1;

function answer(
  api: FakeApi,
  requestId: string,
  environmentId: string,
  status: number | null,
  before = false,
) {
  const result: RunResult = {
    iteration: 1,
    path: [requestId === 'r1' ? 'Auth / Login' : 'Health'],
    method: 'GET',
    outcome:
      status === null
        ? { kind: 'failed', error: { key: 'error.timeout', args: {} } }
        : { kind: 'response', status, elapsedMs: 4 },
    tests: [],
  };
  const runId = nextRun++;
  api.handler?.({
    type: 'comparisonProgress',
    collectionRunId: 7,
    runId,
    requestId,
    environmentId,
    before,
    result,
    outcome: OK,
  });
  return runId;
}

function finish(api: FakeApi, stopped: 'cancelled' | null = null) {
  api.handler?.({ type: 'collectionRunFinished', collectionRunId: 7, stopped });
}

describe('ComparisonArea', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('sends with the roles of the chosen stage and shows who gets what', async () => {
    const { api, workspace } = await setup();
    // The chosen environment is a role, so its stage's roles are preselected.
    expect(await screen.findByRole('checkbox', { name: 'Dev / Customer' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Dev / Guest' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Dev' })).not.toBeChecked();
    await userEvent.click(screen.getByRole('checkbox', { name: 'Dev / Guest' }));
    await userEvent.click(screen.getByRole('checkbox', { name: 'Dev / Guest' }));
    await userEvent.selectOptions(
      screen.getByLabelText('Send first, e.g. a login'),
      'Auth / Login',
    );
    await start(api, 4);
    expect(api.commands.at(-1)).toEqual({
      type: 'startComparison',
      collectionId: 'c1',
      settings: {
        itemId: 'c1',
        environmentIds: ['e2', 'e3'],
        beforeId: 'r1',
        readOnly: true,
        delayMs: 0,
      },
    });

    answer(api, 'r1', 'e2', 200, true);
    answer(api, 'r2', 'e2', 200);
    const table = await screen.findByRole('table', { name: 'Answers per role' });
    expect(within(table).getAllByText('waiting')).toHaveLength(2);
    answer(api, 'r1', 'e3', 200, true);
    const run = answer(api, 'r2', 'e3', 403);
    // Another run's results are not this one's.
    api.handler?.({ type: 'collectionRunFinished', collectionRunId: 99, stopped: null });
    finish(api);
    expect(await screen.findByRole('status')).toHaveTextContent('4 of 4');
    const [, login, health] = within(table).getAllByRole('row');
    expect(login).toHaveTextContent('first');
    expect(health).toHaveTextContent('differs');
    expect(health).toHaveTextContent(/200.*403/);

    await userEvent.click(screen.getByRole('checkbox', { name: 'Only notable ones' }));
    expect(within(table).getAllByRole('row')).toHaveLength(2);

    await userEvent.click(within(table).getByRole('button', { name: /403/ }));
    await userEvent.click(screen.getByRole('button', { name: 'Open response' }));
    expect(workspace.navigation.area).toBe('requests');
    expect(workspace.tabs.active?.saved?.requestId).toBe('r2');
    expect(workspace.tabs.active?.outcomeRun).toBe(run);
  });

  it('records what is expected and shows what differs from it', async () => {
    const { api } = await setup();
    await start(api, 3);
    answer(api, 'r2', 'e2', 200);
    answer(api, 'r2', 'e3', 200);
    answer(api, 'r1', 'e3', null);
    const record = screen.getByRole('button', { name: 'Record as expected' });
    expect(record).toBeDisabled();
    finish(api);
    const known = [
      { requestId: 'r2', environmentId: 'e2', status: 200 },
      { requestId: 'r2', environmentId: 'e3', status: 200 },
    ];
    const recorded = (statuses: ExpectedAccessView['statuses']) =>
      api.answers.push({ type: 'accessExpected', access: { beforeId: null, statuses } });
    recorded(known);
    await userEvent.click(await screen.findByRole('button', { name: 'Record as expected' }));
    // A request without an answer has no status to record.
    expect(api.commands.at(-1)).toEqual({
      type: 'expectAccess',
      collectionId: 'c1',
      beforeId: null,
      statuses: known,
    });
    expect(await screen.findAllByRole('button', { name: /✓ 200/ })).toHaveLength(2);

    // The guest should not have got it.
    await userEvent.click(screen.getAllByRole('button', { name: /✓ 200/ })[1]!);
    const details = screen.getByRole('region', { name: 'Chosen result' });
    expect(details).toHaveTextContent('Health · Dev / Guest');
    const field = within(details).getByLabelText('Expected status');
    expect(field).toHaveValue('200');
    await userEvent.clear(field);
    await userEvent.type(field, '4030');
    await userEvent.click(within(details).getByRole('button', { name: 'Apply' }));
    expect(screen.getByRole('alert')).toHaveTextContent('from 100 to 599');
    await userEvent.type(field, '{Backspace}');
    recorded([known[0]!, { ...known[1]!, status: 403 }]);
    await userEvent.click(within(details).getByRole('button', { name: 'Apply' }));
    expect(api.commands.at(-1)).toMatchObject({ statuses: [{ ...known[1]!, status: 403 }] });
    expect(await screen.findByRole('button', { name: /✗ 200.*expected 403/ })).toBeInTheDocument();
    expect(screen.getByRole('status')).toHaveTextContent('1 not as expected');

    recorded([known[0]!]);
    await userEvent.clear(field);
    await userEvent.click(within(details).getByRole('button', { name: 'Apply' }));
    expect(api.commands.at(-1)).toMatchObject({ statuses: [{ ...known[1]!, status: null }] });
    expect(screen.queryByRole('button', { name: /✗/ })).toBeNull();

    await userEvent.click(screen.getByRole('button', { name: /no response/ }));
    expect(screen.getByRole('region', { name: 'Chosen result' })).toHaveTextContent('time');
  });

  it('starts with the recorded roles, can stop and keeps the results', async () => {
    const { api, workspace } = await setup({
      beforeId: 'r1',
      statuses: [{ requestId: 'r2', environmentId: 'e3', status: 403 }],
    });
    expect(await screen.findByRole('checkbox', { name: 'Dev / Guest' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Dev / Customer' })).not.toBeChecked();
    expect(screen.getByLabelText('Send first, e.g. a login')).toHaveValue('r1');
    await start(api, 2);
    api.answers.push({ type: 'collectionRunCancelled' });
    await userEvent.click(screen.getByRole('button', { name: 'Stop' }));
    expect(api.commands.at(-1)).toEqual({ type: 'cancelCollectionRun', collectionRunId: 7 });
    answer(api, 'r2', 'e3', 403);
    finish(api, 'cancelled');
    expect(await screen.findByText(/Stopped\./)).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: 'One by one' }));
    expect(workspace.runMode).toBe('run');
    expect(workspace.runner.shown?.itemId).toBe('c1');
    await workspace.chooseRunMode('compare');
    expect(workspace.comparison.entries).toHaveLength(1);
  });

  it('warns about requests that write and explains what is wrong', async () => {
    const { api, workspace } = await setup();
    await userEvent.click(
      await screen.findByRole('checkbox', { name: /^Only requests that read/ }),
    );
    expect(screen.getByText(/^Requests that create, change or delete/)).toBeInTheDocument();
    const delay = screen.getByLabelText('Pause between requests (ms)');
    await userEvent.type(delay, 'x');
    await userEvent.click(screen.getByRole('button', { name: 'Compare' }));
    expect(screen.getByRole('alert')).toHaveTextContent('Pause: a whole number');
    await userEvent.clear(delay);
    for (const name of ['Dev / Customer', 'Dev / Guest']) {
      await userEvent.click(screen.getByRole('checkbox', { name }));
    }
    await userEvent.click(screen.getByRole('button', { name: 'Compare' }));
    expect(screen.getByRole('alert')).toHaveTextContent('Choose at least one environment.');
    expect(api.commands).toHaveLength(0);
    await userEvent.click(screen.getByRole('checkbox', { name: 'Dev' }));
    api.answers.push({ fail: { key: 'error.nothing_to_run', args: {} } });
    await workspace.startRun();
    expect(api.commands.at(-1)).toMatchObject({
      settings: { environmentIds: ['e1'], readOnly: false, delayMs: 0 },
    });
    expect(await screen.findByRole('alert')).toBeInTheDocument();
  });

  it('tells that there are no environments and follows the collection', async () => {
    const { api, workspace } = await setup(NOTHING, { ...shop(), environments: [] });
    expect(await screen.findByText('This collection has no environments yet.')).toBeInTheDocument();
    workspace.collections.apply({ ...shopWithRoles(), id: 'c2', name: 'Bank' });
    api.queryAnswers.push({ fail: { key: 'error.unknown_collection', args: {} } });
    await workspace.chooseCollection('c2');
    expect(await screen.findByRole('heading', { name: /“Bank”/ })).toBeInTheDocument();
    expect(screen.getByRole('alert')).toBeInTheDocument();
  });
});
