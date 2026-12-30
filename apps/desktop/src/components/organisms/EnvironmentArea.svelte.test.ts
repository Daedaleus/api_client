import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import type { CollectionView, VariableDraft } from '../../lib/types';
import { Workspace } from '../../lib/workspace/workspace.svelte';
import { changed, FakeApi, memoryStorage, shop } from '../../test/fake-api';
import EnvironmentArea from './EnvironmentArea.svelte';

const plain = (name: string, value: string, enabled = true): VariableDraft => ({
  name,
  value,
  enabled,
  secret: false,
});

/** `Shop` with a collection variable and the environments Dev and Prod. */
function collection(): CollectionView {
  const view = shop();
  view.variables = [plain('shopId', '1')];
  view.environments.push({
    id: 'e2',
    name: 'Prod',
    parentId: null,
    color: 'red',
    readOnly: false,
    variables: [plain('shopId', '7'), plain('trace', 'on', false)],
  });
  return view;
}

/** The fake answers every `variableUses` and `recipients` query. */
class TableApi extends FakeApi {
  uses = [
    { name: 'baseUrl', requestIds: ['r1', 'r2'] },
    { name: 'token', requestIds: ['r1'] },
    { name: 'shopId', requestIds: ['r2'] },
  ];
  recipients = ['age1me', 'age1ci'];

  override async query(query: Parameters<FakeApi['query']>[0]) {
    if (query.type === 'variableUses') return { type: 'variableUses' as const, uses: this.uses };
    if (query.type === 'recipients') {
      const recipients = {
        own: 'age1me',
        mine: ['age1me'],
        recipients: this.recipients,
        sourceLogin: false,
      };
      return { type: 'recipients' as const, recipients };
    }
    return super.query(query);
  }
}

async function setup(view = collection(), prepare: (api: TableApi) => void = () => {}) {
  const api = new TableApi();
  prepare(api);
  const storage = memoryStorage({ activeEnvironments: JSON.stringify({ c1: 'e2' }) });
  const workspace = new Workspace(api, storage);
  workspace.collections.apply(view);
  workspace.go('environments');
  render(EnvironmentArea, { workspace });
  await waitFor(() => expect(workspace.environmentTable.recipients).not.toBeNull());
  return { api, workspace, table: workspace.environmentTable };
}

const field = (name: string) => screen.getByLabelText(name);

describe('EnvironmentArea', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('shows a sub-environment with what it takes over', async () => {
    const view = collection();
    view.environments.push({
      id: 'e3',
      name: 'Customer',
      parentId: 'e2',
      color: null,
      readOnly: false,
      variables: [plain('user', 'carl')],
    });
    const { workspace, table } = await setup(view, (api) => {
      api.uses = [
        { name: 'shopId', requestIds: ['r1'] },
        { name: 'user', requestIds: ['r1'] },
      ];
    });
    expect(table.columns.map(({ name }) => name)).toEqual(['', 'Dev', 'Prod', 'Prod / Customer']);
    expect(table.columns.at(-1)?.color).toBe('red');
    expect(table.cell('e3', 'shopId').state).toBe('inherited');
    // Prod passes on what it has; the role below has the user.
    expect(table.missing).toEqual([{ name: 'user', where: ['Dev'], requestIds: ['r1'] }]);

    workspace.environments.choose('c1', 'e3');
    const layers = workspace.environments.layers(table.collection);
    expect(table.origin('shopId', layers, null).map(({ value }) => value)).toEqual([
      '1',
      '7',
      null,
    ]);
  });

  it('creates an environment below another one', async () => {
    const { api, workspace } = await setup();
    const add = screen.getByRole('button', { name: 'New sub-environment of “Prod”' });
    await userEvent.click(add);
    const dialog = workspace.dialogs.current;
    if (dialog?.kind !== 'name') throw new Error('no question');
    expect(dialog.title).toEqual({ key: 'dialog.new_sub_environment', args: { name: 'Prod' } });
    const created = collection();
    api.answers.push(changed(created, 'e2'));
    dialog.answer('Customer');
    await waitFor(() =>
      expect(api.commands.at(-1)).toEqual({
        type: 'createEnvironment',
        collectionId: 'c1',
        name: 'Customer',
        parentId: 'e2',
      }),
    );
  });

  it('shows values side by side and what is inherited, missing or off', async () => {
    await setup();
    const table = screen.getByRole('table', { name: 'Variables' });
    const heads = within(table).getAllByRole('columnheader');
    expect(heads.slice(0, 4).map((head) => head.textContent?.trim())).toEqual([
      'Variable',
      'Collection',
      'Dev',
      expect.stringMatching(/^Prod\s+active$/),
    ]);
    expect(field('shopId in Collection')).toHaveValue('1');
    expect(field('shopId in Dev')).toHaveAttribute('placeholder', 'inherited');
    expect(field('shopId in Prod')).toHaveValue('7');
    expect(field('baseUrl in Prod')).toHaveAttribute('placeholder', 'missing');
    expect(field('baseUrl in Collection')).toHaveAttribute('placeholder', 'empty');
    expect(field('token in Dev')).toHaveAttribute('placeholder', '••••••••');
    expect(field('token in Dev')).toHaveAttribute('type', 'password');
    expect(field('trace in Prod')).toHaveAttribute('placeholder', 'switched off');
    expect(field('trace in Prod')).toHaveValue('');
  });

  it('lists what is missing with the requests that need it', async () => {
    const { workspace } = await setup();
    const missing = screen.getByRole('list', { name: 'Missing values' });
    expect(missing).toHaveTextContent('baseUrl is missing in Prod. Requests that need it: 2');
    expect(missing).toHaveTextContent('token is missing in Prod. Requests that need it: 1');
    expect(missing).not.toHaveTextContent('shopId');
    await userEvent.click(screen.getAllByText('baseUrl', { selector: 'summary code' })[0]!);
    await userEvent.click(screen.getAllByRole('button', { name: 'Auth/Login' })[0]!);
    await waitFor(() => expect(workspace.navigation.area).toBe('requests'));
    expect(workspace.tabs.active?.saved?.requestId).toBe('r1');
  });

  it('points at the collection when there is no environment', async () => {
    const view = shop();
    view.environments = [];
    await setup(view, (api) => (api.recipients = []));
    expect(screen.getByRole('list', { name: 'Missing values' })).toHaveTextContent(
      'token is not set anywhere.',
    );
    expect(field('token in Collection')).toHaveAttribute('placeholder', 'missing');
    expect(screen.getByText(/^Nobody yet/)).toBeInTheDocument();
  });

  it('saves only the changed columns and keeps the other rows', async () => {
    const { api, table } = await setup();
    const save = screen.getByRole('button', { name: 'Save' });
    expect(save).toBeDisabled();
    await userEvent.type(field('baseUrl in Prod'), 'https://shop');
    await userEvent.type(field('token in Prod'), 'new');
    // A secret in Dev: one here as well.
    expect(field('token in Prod')).toHaveAttribute('type', 'password');
    await userEvent.type(field('trace in Prod'), 'x');
    await userEvent.clear(field('shopId in Collection'));
    expect(screen.queryByRole('list', { name: 'Missing values' })).toHaveTextContent(
      'shopId is missing in Dev',
    );

    const saved = collection();
    api.answers.push(changed(saved), changed(saved));
    await userEvent.click(save);
    await waitFor(() => expect(table.dirty).toBe(false));
    const environment = api.commands.find((command) => command.type === 'saveEnvironment');
    expect(environment).toMatchObject({
      collectionId: 'c1',
      environment: {
        id: 'e2',
        name: 'Prod',
        variables: [
          plain('shopId', '7'),
          plain('trace', 'x'),
          plain('baseUrl', 'https://shop'),
          { ...plain('token', 'new'), secret: true },
        ],
      },
    });
    const defaults = api.commands.find((command) => command.type === 'saveDefaults');
    expect(defaults).toMatchObject({ itemId: 'c1', variables: [], auth: { kind: 'inherit' } });
    expect(api.commands).toHaveLength(2);
  });

  it('takes a change back when the old value returns', async () => {
    const { table } = await setup();
    await userEvent.type(field('shopId in Prod'), '8');
    expect(table.dirty).toBe(true);
    await userEvent.type(field('shopId in Prod'), '{Backspace}');
    expect(table.dirty).toBe(false);
    // Emptying a stored secret again keeps it.
    await userEvent.type(field('token in Dev'), 'x');
    await userEvent.type(field('token in Dev'), '{Backspace}');
    expect(table.dirty).toBe(false);
    await userEvent.type(field('trace in Dev'), 'y');
    await userEvent.clear(field('trace in Dev'));
    expect(table.dirty).toBe(false);
    await userEvent.type(field('trace in Dev'), 'y');
    await userEvent.click(screen.getByRole('button', { name: 'Discard' }));
    expect(field('trace in Dev')).toHaveValue('');
    expect(table.dirty).toBe(false);
  });

  it('makes a value a secret, but not a stored secret a plain value', async () => {
    const { table } = await setup();
    expect(screen.queryByRole('button', { name: 'token in Dev as a secret' })).toBeNull();
    const toggle = screen.getByRole('button', { name: 'baseUrl in Dev as a secret' });
    await userEvent.click(toggle);
    expect(field('baseUrl in Dev')).toHaveAttribute('type', 'password');
    await userEvent.click(toggle);
    expect(table.dirty).toBe(false);
    table.toggleSecret('e1', 'token');
    expect(table.dirty).toBe(false);
    // The collection can have secrets too.
    await userEvent.click(screen.getByRole('button', { name: 'shopId in Collection as a secret' }));
    expect(field('shopId in Collection')).toHaveAttribute('type', 'password');
    expect(table.dirty).toBe(true);
  });

  it('adds and removes variables', async () => {
    const { api, workspace, table } = await setup();
    await userEvent.click(screen.getByRole('button', { name: 'New variable' }));
    expect(workspace.dialogs.current?.kind).toBe('name');
    workspace.dialogs.current = null;
    table.add('  ');
    expect(table.dirty).toBe(false);
    table.add(' constructor ');
    await userEvent.type(await screen.findByLabelText('constructor in Dev'), 'v');
    expect(table.names).toContain('constructor');
    await userEvent.click(
      screen.getByRole('button', { name: 'Remove variable “constructor” everywhere' }),
    );
    expect(table.names).not.toContain('constructor');
    expect(table.dirty).toBe(false);

    await userEvent.click(
      screen.getByRole('button', { name: 'Remove variable “trace” everywhere' }),
    );
    expect(table.names).not.toContain('trace');
    const after = collection();
    after.environments[1]!.variables.pop();
    api.answers.push(changed(after));
    await table.save();
    expect(api.commands).toHaveLength(1);
    expect(api.commands[0]).toMatchObject({
      type: 'saveEnvironment',
      environment: { id: 'e2', variables: [plain('shopId', '7')] },
    });
  });

  it('keeps what could not be saved', async () => {
    const { api, table } = await setup();
    await userEvent.type(field('trace in Dev'), 'y');
    api.answers.push({ fail: { key: 'error.empty_name', args: {} } });
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByRole('alert')).toBeInTheDocument();
    expect(table.dirty).toBe(true);
    expect(field('trace in Dev')).toHaveValue('y');
  });

  it('explains which value wins', async () => {
    const { workspace } = await setup();
    await userEvent.click(screen.getByRole('button', { name: 'shopId' }));
    const steps = () => screen.getAllByRole('listitem').map((item) => item.textContent?.trim());
    expect(steps()).toEqual(expect.arrayContaining(['Collection: 1', 'Prod: 7']));
    expect(screen.getByRole('status')).toHaveTextContent('Sent: 7');

    await workspace.tabs.openSaved('c1', 'r1');
    workspace.go('environments');
    workspace.tabs.active!.draft.variables = [plain('shopId', '9')];
    await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent('Sent: 9'));
    expect(steps()).toEqual(expect.arrayContaining(['Auth: not set', 'Request: 9']));

    await userEvent.click(screen.getByRole('button', { name: 'token' }));
    expect(screen.getByRole('status')).toHaveTextContent('No value');
  });

  it('shows who can read the secrets', async () => {
    const { workspace } = await setup();
    expect(screen.getByText('age1ci')).toBeInTheDocument();
    expect(screen.getByText('you')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Change recipients …' }));
    await waitFor(() => expect(workspace.recipients.editing?.list).toEqual(['age1me', 'age1ci']));
  });

  it('opens an environment and adds one without the dialog', async () => {
    const { api, workspace } = await setup();
    await userEvent.click(screen.getByRole('button', { name: 'Edit environment “Dev”' }));
    expect(workspace.editing?.draft.id).toBe('e1');
    workspace.editing = null;
    await userEvent.click(screen.getByRole('button', { name: 'New environment' }));
    api.answers.push(changed(collection(), 'e2'));
    const dialog = workspace.dialogs.current;
    if (dialog?.kind !== 'name') throw new Error('no question');
    dialog.answer('Prod');
    await waitFor(() => expect(api.commands.at(-1)?.type).toBe('createEnvironment'));
    expect(workspace.editing).toBeNull();
  });
});
