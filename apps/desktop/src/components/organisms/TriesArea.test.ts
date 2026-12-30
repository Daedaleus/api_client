import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import type { TryPlaceView } from '../../lib/types';
import { Workspace } from '../../lib/workspace/workspace.svelte';
import { FakeApi, OK, memoryStorage, shop } from '../../test/fake-api';
import TriesArea from './TriesArea.svelte';

const PLACES: TryPlaceView[] = [
  { place: { kind: 'variable', name: 'baseUrl' }, name: 'baseUrl', current: '' },
  { place: { kind: 'query', index: 0 }, name: 'id', current: '1' },
  { place: { kind: 'json', pointer: '/note' }, name: '/note', current: 'n'.repeat(50) },
];

async function setup(itemId = 'r2', places = PLACES) {
  const api = new FakeApi();
  const storage = memoryStorage({ activeEnvironments: JSON.stringify({ c1: 'e1' }) });
  const workspace = new Workspace(api, storage);
  workspace.collections.apply(shop());
  await workspace.connect();
  render(TriesArea, { workspace });
  if (itemId !== 'c1') api.queryAnswers.push({ type: 'tryPlaces', places });
  await workspace.openTries('c1', itemId, 'Health');
  return { api, workspace, tries: workspace.tries };
}

async function fill(label: string, text: string) {
  const input = screen.getByLabelText(label);
  await userEvent.clear(input);
  await userEvent.type(input, text);
}

const press = (name: string) => userEvent.click(screen.getByRole('button', { name }));

function answer(api: FakeApi, iteration: number, status: number | null, sizeBytes = 2) {
  api.handler?.({
    type: 'valueTried',
    collectionRunId: 7,
    runId: 100 + iteration,
    result: {
      iteration,
      path: ['Health'],
      method: 'GET',
      outcome:
        status === null
          ? { kind: 'failed', error: { key: 'error.timeout', args: {} } }
          : { kind: 'response', status, elapsedMs: 4 },
      tests: [],
    },
    outcome:
      status === null
        ? { kind: 'failed', error: { key: 'error.timeout', args: {} }, logs: [], tests: [] }
        : { ...OK, status, sizeBytes, body: { ...OK.body, text: `answer ${iteration}` } },
  } as Parameters<NonNullable<FakeApi['handler']>>[0]);
}

describe('TriesArea', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('sends a range of numbers and marks what is unlike the others', async () => {
    const { api, workspace, tries } = await setup();
    const place = await screen.findByLabelText('Place');
    await userEvent.selectOptions(place, 'id (1)');
    expect(within(place).getByRole('option', { name: `/note (${'n'.repeat(40)}…)` })).toBeVisible();
    await fill('To', '6');
    api.answers.push({ type: 'collectionRunStarted', collectionRunId: 7, total: 6 });
    await press('Try');
    expect(api.commands.at(-1)).toEqual({
      type: 'startTries',
      collectionId: 'c1',
      settings: {
        requestId: 'r2',
        environmentId: 'e1',
        place: { kind: 'query', index: 0 },
        values: ['1', '2', '3', '4', '5', '6'],
        delayMs: 100,
      },
    });

    answer(api, 1, 404);
    // Neither another run nor another target disturbs this one.
    api.handler?.({ type: 'collectionRunFinished', collectionRunId: 9, stopped: null });
    await workspace.openTries('c1', 'r1', 'Login');
    expect(tries.shown?.itemId).toBe('r2');
    answer(api, 2, 200, 3000);
    answer(api, 3, null);
    for (const iteration of [4, 5, 6]) answer(api, iteration, 404);
    api.handler?.({ type: 'collectionRunFinished', collectionRunId: 7, stopped: null });

    expect(await screen.findByText(/2 notable/)).toBeInTheDocument();
    await userEvent.click(screen.getByLabelText('Only notable ones'));
    const table = screen.getByRole('table', { name: 'Answers per value' });
    const rows = within(table).getAllByRole('row').slice(1);
    expect(rows).toHaveLength(2);
    expect(rows[0]).toHaveTextContent('●200');

    await press('2');
    expect(screen.getByText('answer 2')).toBeInTheDocument();
    await press('3');
    expect(screen.getByRole('region', { name: 'Chosen result' })).toHaveTextContent('Timed out');
    await press('2');
    await press('Open response');
    expect(workspace.tabs.active?.outcomeRun).toBe(102);
  });

  it('sends a list and can be stopped', async () => {
    const { api, tries } = await setup();
    await userEvent.selectOptions(await screen.findByLabelText('Values'), 'List');
    await userEvent.type(screen.getByLabelText('One value per line'), 'a{Enter}b');
    api.answers.push({ type: 'collectionRunStarted', collectionRunId: 7, total: 2 });
    await press('Try');
    expect(tries.running).toBe(7);
    answer(api, 1, 200);
    expect(await screen.findByRole('button', { name: 'a' })).toBeInTheDocument();
    api.answers.push({ type: 'collectionRunCancelled' });
    await press('Stop');
    api.handler?.({ type: 'collectionRunFinished', collectionRunId: 7, stopped: 'cancelled' });
    expect(await screen.findByText(/Stopped\./)).toBeInTheDocument();

    // Coming back keeps the results and reads the places again.
    api.queryAnswers.push({ type: 'tryPlaces', places: [] });
    await tries.open({ collectionId: 'c1', itemId: 'r2', name: 'Health' });
    expect(tries.entries).toHaveLength(1);
    expect(await screen.findByText(/^This request has no place/)).toBeInTheDocument();
  });

  it('lets choose a request, also one that writes', async () => {
    const { api, workspace } = await setup('c1');
    await press('Try');
    expect(await screen.findByRole('alert')).toHaveTextContent('Choose a request and a place.');
    api.queryAnswers.push({ type: 'tryPlaces', places: PLACES });
    await userEvent.selectOptions(screen.getByLabelText('Request'), 'r1');
    expect(await screen.findByText(/once per value/)).toBeInTheDocument();
    await press('One by one');
    expect(workspace.runMode).toBe('run');
  });

  it('says what is wrong', async () => {
    const { api, tries } = await setup();
    await fill('From', 'x');
    await press('Try');
    expect(await screen.findByRole('alert')).toHaveTextContent('Range: whole numbers');
    await fill('From', '1');
    await fill('Pause between requests (ms)', 'x');
    await press('Try');
    expect(screen.getByRole('alert')).toHaveTextContent('Pause: a whole number');
    await fill('Pause between requests (ms)', '0');
    api.answers.push({ fail: { key: 'error.try_place_gone', args: {} } });
    await press('Try');
    expect(screen.getByRole('alert')).toHaveTextContent('Choose it again.');
    api.queryAnswers.push({ fail: { key: 'error.unknown_item', args: {} } });
    await tries.loadPlaces();
    expect(tries.places).toEqual([]);
    expect(tries.error?.key).toBe('error.unknown_item');
  });
});
