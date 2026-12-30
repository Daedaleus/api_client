import { currentCompletions, startCompletion } from '@codemirror/autocomplete';
import { EditorView } from '@codemirror/view';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import type { CollectionView, FlowResult, FlowTimelineEntry } from '../../lib/types';
import { Workspace } from '../../lib/workspace/workspace.svelte';
import { changed, FakeApi, memoryStorage, OK, shop } from '../../test/fake-api';
import FlowArea from './FlowArea.svelte';

const withFlows = (...flows: string[]): CollectionView => ({ ...shop(), flows });
const source = (text: string) => ({ type: 'flow', source: text }) as const;

const at = (depth: number, event: FlowTimelineEntry['event']): FlowTimelineEntry => ({
  depth,
  startMs: 2,
  elapsedMs: 7,
  event,
});

const order: FlowResult = {
  name: 'order',
  error: null,
  tests: [
    {
      name: 'signs in',
      failure: null,
      retried: ['timeout (line 2)'],
      elapsedMs: 5,
      timeline: [],
    },
    {
      name: 'creates',
      failure: 'expected 500 to be 201 (line 4)',
      retried: [],
      elapsedMs: 9,
      timeline: [
        at(0, { kind: 'step', name: 'orders', failure: 'expected 500 to be 201 (line 4)' }),
        at(1, {
          kind: 'request',
          request: {
            path: 'Auth/Login',
            method: 'POST',
            outcome: { kind: 'response', status: 500, elapsedMs: 7 },
            runId: 7,
          },
        }),
        at(2, { kind: 'log', text: 'token t0k' }),
        at(1, { kind: 'check', text: 'expected 500 to be 201', passed: false }),
        at(1, { kind: 'check', text: 'expected 1 to be 1', passed: true }),
        at(0, { kind: 'retry', attempt: 2 }),
        at(0, {
          kind: 'request',
          request: {
            path: 'Health',
            method: 'GET',
            outcome: { kind: 'failed', error: { key: 'error.empty_url', args: {} } },
            runId: null,
          },
        }),
      ],
    },
  ],
};

/** The area for `Shop` with these flows; the first one is `source of a`. */
async function setup(...flows: string[]) {
  const api = new FakeApi();
  const storage = memoryStorage({ activeEnvironments: JSON.stringify({ c1: 'e1' }) });
  const workspace = new Workspace(api, storage);
  workspace.collections.apply(shop());
  await workspace.connect();
  api.queryAnswers.push({ type: 'collection', collection: withFlows(...flows) });
  if (flows.length > 0) api.queryAnswers.push(source('source of a'));
  render(FlowArea, { workspace });
  await workspace.openFlows('c1');
  return { api, workspace, storage, flows: workspace.flows };
}

/** Answers the open question with `ok`. */
async function answer({ dialogs }: Workspace, ok: boolean) {
  await waitFor(() => expect(dialogs.current).not.toBeNull());
  const question = dialogs.current;
  if (question?.kind !== 'confirm') throw new Error('expected a question');
  question.answer(ok);
}

/** Answers the open question for a name. */
async function answerName({ dialogs }: Workspace, name: string) {
  await waitFor(() => expect(dialogs.current).not.toBeNull());
  const question = dialogs.current;
  if (question?.kind !== 'name') throw new Error('expected a question for a name');
  question.answer(name);
}

const editor = () =>
  EditorView.findFromDOM(screen.getByRole('textbox', { name: 'Code of the flow' }))!;
const click = (name: string) => userEvent.click(screen.getByRole('button', { name }));

describe('FlowArea', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('creates a flow that sends the first request, and saves changes', async () => {
    const { api, workspace, flows } = await setup();
    expect(screen.getByText('No flows yet.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Run flow' })).toBeDisabled();
    api.answers.push(changed(withFlows('my-order'), 'my-order'));
    const created = flows.create();
    await answerName(workspace, 'My order');
    await created;
    expect(api.commands.at(-1)).toMatchObject({ type: 'createFlow', name: 'My order' });
    await waitFor(() => expect(editor().state.doc.toString()).toContain('send("Auth/Login")'));

    editor().dispatch({ changes: { from: 0, insert: '// new\n' } });
    expect(await screen.findByRole('button', { name: 'my-order •' })).toBeInTheDocument();
    api.answers.push({ type: 'flowSaved' });
    await click('Save');
    await waitFor(() => expect(flows.dirty).toBe(false));
    expect(api.commands.at(-1)).toMatchObject({ type: 'saveFlow', name: 'my-order' });
  });

  it('suggests the requests and variables of the collection', async () => {
    const { workspace, flows } = await setup('order');
    const names = () => workspace.flowAssist.names!();
    expect(names().requests).toContainEqual({ path: 'Auth/Login', method: 'POST' });
    expect(names().variables).toEqual(
      expect.arrayContaining(shop().variables.map((variable) => variable.name)),
    );
    const { length } = editor().state.doc;
    editor().dispatch({
      changes: { from: length, insert: "\nsend('" },
      selection: { anchor: length + 7 },
    });
    startCompletion(editor());
    await waitFor(() =>
      expect(currentCompletions(editor().state).map(({ label }) => label)).toContain('Auth/Login'),
    );
    flows.shown = null;
    expect(names()).toEqual({ requests: [], variables: [] });
  });

  it('saves, runs and shows what each test did', async () => {
    const { api, workspace, flows } = await setup('order', 'other');
    editor().dispatch({ changes: { from: 0, insert: '// x\n' } });
    api.answers.push(
      { type: 'flowSaved' },
      { type: 'collectionRunStarted', collectionRunId: 4, total: 1 },
    );
    await click('Run flow');
    expect(api.commands.map((command) => command.type)).toEqual(['saveFlow', 'startFlowRun']);
    expect(api.commands.at(-1)).toMatchObject({ environmentId: 'e1', name: 'order' });
    expect(screen.getByRole('status')).toHaveTextContent('0 of 1');

    // Results of other runs are not ours.
    api.handler?.({ type: 'flowFinished', collectionRunId: 99, result: order });
    api.handler?.({ type: 'flowFinished', collectionRunId: 4, result: order });
    api.handler?.({ type: 'collectionRunFinished', collectionRunId: 4, stopped: null });
    const results = await screen.findByRole('list', { name: 'Results' });
    expect(within(results).getByText('expected 500 to be 201 (line 4)')).toBeInTheDocument();
    const timeline = within(results).getByRole('list', { name: 'Timeline' });
    expect(timeline).toHaveTextContent('✗ orders');
    expect(timeline).toHaveTextContent('✓ expected 1 to be 1');
    expect(timeline).toHaveTextContent('Attempt 2');
    expect(timeline.querySelectorAll('.flow-timeline__station')).toHaveLength(3);
    expect(screen.getByText('1 of 2 passed')).toBeInTheDocument();
    expect(results).toHaveTextContent('POST Auth/Login – 500');
    expect(results).toHaveTextContent('token t0k');
    expect(results).toHaveTextContent('retried 1×');
    expect(within(results).getByText('timeout (line 2)')).toBeInTheDocument();
    expect(results.querySelectorAll('details[open]')).toHaveLength(1);
    expect(screen.getByRole('status')).toHaveTextContent('Not everything passed.');

    workspace.environments.choose('c1', null);
    api.answers.push({ type: 'collectionRunStarted', collectionRunId: 5, total: 2 });
    await click('Run all');
    expect(api.commands.at(-1)).toMatchObject({ environmentId: null, name: null });
    api.answers.push({ type: 'collectionRunCancelled' });
    await click('Stop');
    expect(api.commands.at(-1)).toEqual({ type: 'cancelCollectionRun', collectionRunId: 5 });
    api.handler?.({
      type: 'flowFinished',
      collectionRunId: 5,
      result: { name: 'x', tests: [], error: { key: 'error.flow', args: { detail: 'cancelled' } } },
    });
    api.handler?.({ type: 'collectionRunFinished', collectionRunId: 5, stopped: 'cancelled' });
    expect(await screen.findByText('Flow broke off: cancelled')).toBeInTheDocument();
    expect(flows.running).toBeNull();
    expect(flows.cancelled).toBe(true);
  });

  it('opens a sent request with its response', async () => {
    const { api, workspace, flows } = await setup('order');
    api.answers.push({ type: 'collectionRunStarted', collectionRunId: 4, total: 1 });
    await flows.run('all');
    api.handler?.({
      type: 'flowRequestSent',
      collectionRunId: 4,
      runId: 7,
      requestId: 'r-login',
      outcome: OK,
    });
    api.handler?.({ type: 'flowFinished', collectionRunId: 4, result: order });
    await userEvent.click(await screen.findByRole('button', { name: 'POST Auth/Login' }));
    // The request shows up in its tab, the flow stays as it was.
    await waitFor(() => expect(workspace.navigation.area).toBe('requests'));
    expect(flows.selected).toBe('order');
    expect(workspace.tabs.active?.outcome).toEqual(OK);
    expect(workspace.tabs.active?.outcomeRun).toBe(7);
    // XML answers of the run are there to complete paths in scripts.
    expect(workspace.flowAssist.names!().xml).toEqual([]);
    const body = { ...OK.body, text: '<a/>', xml: true };
    api.handler?.({
      type: 'flowRequestSent',
      collectionRunId: 4,
      runId: 8,
      requestId: 'r-login',
      outcome: { ...OK, body },
    });
    expect(workspace.flowAssist.names!().xml).toEqual(['<a/>']);
    // Nothing is known about other sendings.
    await flows.openRequest(99);
    expect(flows.error).toBeNull();
  });

  it('asks before unsaved changes are lost', async () => {
    const { api, workspace, flows } = await setup('a', 'b');
    editor().dispatch({ changes: { from: 0, insert: 'x' } });
    const kept = flows.select('b');
    await answer(workspace, false);
    await kept;
    expect(flows.selected).toBe('a');
    api.queryAnswers.push(source('source of b'));
    const left = flows.select('b');
    await answer(workspace, true);
    await left;
    await waitFor(() => expect(editor().state.doc.toString()).toBe('source of b'));
  });

  it('keeps unsaved text while elsewhere and for the next start', async () => {
    const { api, workspace, storage, flows } = await setup('a', 'b');
    flows.source = 'unsaved';
    flows.rememberDraft();
    workspace.go('requests');
    api.queryAnswers.push({ type: 'collection', collection: withFlows('a', 'b') });
    await workspace.showArea('flows');
    expect(flows.source).toBe('unsaved');

    // The next start opens the flow with the unsaved text.
    const again = new Workspace(api, storage);
    again.collections.apply(shop());
    api.queryAnswers.push(
      { type: 'collection', collection: withFlows('b', 'a') },
      source('source of a'),
    );
    await again.openFlows('c1');
    expect(again.flows.selected).toBe('a');
    expect(again.flows.source).toBe('unsaved');
    expect(again.flows.dirty).toBe(true);
    api.answers.push({ type: 'flowSaved' });
    await again.flows.save();
    expect(storage.getItem('flowDrafts')).toBe('{}');
  });

  it('inserts requests at the cursor and leads to the failed line', async () => {
    const { api, flows } = await setup('order');
    const text = "test('a', async () => {\n\n});";
    flows.source = text;
    await waitFor(() => expect(editor().state.doc.toString()).toBe(text));
    flows.insertRequest('r1');
    flows.insertRequest('r1');
    flows.insertRequest('gone');
    const line = '  await send("Auth/Login");';
    await waitFor(() =>
      expect(flows.source).toBe(`test('a', async () => {\n${line}\n${line}\n\n});`),
    );
    // A blank line is used instead of adding one.
    editor().dispatch({ selection: { anchor: editor().state.doc.line(4).from } });
    flows.insertRequest('r1');
    await waitFor(() => expect(flows.source.split('\n')).toHaveLength(5));

    api.answers.push(
      { type: 'flowSaved' },
      { type: 'collectionRunStarted', collectionRunId: 4, total: 1 },
    );
    await flows.run('all');
    api.handler?.({ type: 'flowFinished', collectionRunId: 4, result: order });
    await userEvent.click(await screen.findByRole('button', { name: 'Go to line 4' }));
    await waitFor(() => {
      const { doc, selection } = editor().state;
      expect(doc.lineAt(selection.main.head).number).toBe(4);
    });
  });

  it('deletes a flow after asking and shows the next', async () => {
    const { api, workspace, flows } = await setup('a', 'b');
    api.answers.push(changed(withFlows('b')));
    api.queryAnswers.push(source('source of b'));
    const removed = flows.remove();
    await answer(workspace, true);
    await removed;
    expect(api.commands).toEqual([{ type: 'deleteFlow', collectionId: 'c1', name: 'a' }]);
    expect(flows.selected).toBe('b');
  });

  it('keeps results while elsewhere and shows failures', async () => {
    const { api, workspace, flows } = await setup('order');
    api.answers.push({ type: 'collectionRunStarted', collectionRunId: 1, total: 1 });
    await flows.run('all');
    workspace.go('requests');
    api.handler?.({ type: 'flowFinished', collectionRunId: 1, result: order });
    // While it runs, the area opens with the running collection.
    api.queryAnswers.push(
      { type: 'collection', collection: withFlows('order') },
      { fail: { key: 'error.unknown_flow', args: { name: 'order' } } },
    );
    await workspace.openFlows('c2');
    expect(flows.shown).toBe('c1');
    expect(flows.results).toHaveLength(1);
    expect(await screen.findByRole('alert')).toHaveTextContent('No flow named “order”.');
  });
});
