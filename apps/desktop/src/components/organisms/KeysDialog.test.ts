import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import type { UserKey } from '../../lib/types';
import { Dialogs } from '../../lib/workspace/dialogs.svelte';
import { KeysState } from '../../lib/workspace/keys.svelte';
import { FakeApi } from '../../test/fake-api';
import KeysDialog from './KeysDialog.svelte';

const OWN: UserKey = { public: 'age1me', origin: 'own' };
const TEAM: UserKey = { public: 'age1team', origin: 'importedAge' };
const SSH: UserKey = { public: 'ssh-ed25519 AAAA', origin: 'importedSsh' };
const FOUND: UserKey = { public: 'ssh-rsa BBBB', origin: 'sshFolder' };

const failure = (key: string) => ({ fail: { key, args: {} } });
const button = (name: string) => screen.getByRole('button', { name });

async function setup(list: UserKey[] = [OWN]) {
  const api = new FakeApi();
  const dialogs = new Dialogs();
  const keys = new KeysState(api, dialogs);
  api.queryAnswers.push({ type: 'keys', keys: list });
  await keys.open();
  render(KeysDialog, { keys });
  return { api, dialogs, keys };
}

describe('KeysDialog', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('lists the keys and offers what is possible with each', async () => {
    await setup([OWN, TEAM, SSH, FOUND]);
    expect(screen.getAllByRole('listitem')).toHaveLength(4);
    expect(screen.getByText(/^Your own key/)).toBeInTheDocument();
    expect(screen.getByText(/found automatically/)).toBeInTheDocument();
    expect(screen.getAllByRole('button', { name: 'Use as own' })).toHaveLength(1);
    expect(screen.getAllByRole('button', { name: 'Remove key' })).toHaveLength(2);
  });

  it('adds a pasted key and forgets the text', async () => {
    const { api, keys } = await setup([]);
    const changed = vi.fn();
    keys.onchanged = changed;
    expect(screen.getByText(/No key yet/)).toBeInTheDocument();
    expect(button('Add')).toBeDisabled();
    const input = screen.getByLabelText('Paste an age or SSH key');
    await userEvent.type(input, 'AGE-SECRET-KEY-1X');
    api.answers.push({ type: 'keysChanged', keys: [OWN] });
    await userEvent.click(button('Add'));
    expect(api.commands.at(-1)).toEqual({
      type: 'importKey',
      key: { key: { from: 'text', text: 'AGE-SECRET-KEY-1X' }, passphrase: null },
    });
    expect(await screen.findByText('age1me')).toBeInTheDocument();
    expect(input).toHaveValue('');
    expect(changed).toHaveBeenCalledOnce();
  });

  it('asks for the passphrase of a protected file, again if it is wrong', async () => {
    const { api } = await setup();
    await userEvent.click(button('From a file …'));
    expect(api.commands).toEqual([]);

    api.file = 'C:/keys/team';
    api.answers.push(failure('error.key_passphrase_needed'));
    await userEvent.click(button('From a file …'));
    const field = await screen.findByLabelText('Passphrase of the key');
    expect(screen.getByText('C:/keys/team')).toBeInTheDocument();
    expect(screen.queryByRole('alert')).toBeNull();

    await userEvent.type(field, 'wrong');
    api.answers.push(failure('error.key_passphrase_wrong'));
    await userEvent.click(button('Add'));
    expect(await screen.findByRole('alert')).toHaveTextContent('does not fit');

    await userEvent.clear(field);
    await userEvent.type(field, 'open');
    api.answers.push({ type: 'keysChanged', keys: [OWN, SSH] });
    await userEvent.click(button('Add'));
    expect(api.commands.at(-1)).toEqual({
      type: 'importKey',
      key: { key: { from: 'file', path: 'C:/keys/team' }, passphrase: 'open' },
    });
    await vi.waitFor(() => expect(screen.queryByLabelText('Passphrase of the key')).toBeNull());
  });

  it('gives up adding a protected key', async () => {
    const { api } = await setup();
    api.file = 'C:/keys/team';
    api.answers.push(failure('error.key_passphrase_needed'));
    await userEvent.click(button('From a file …'));
    await userEvent.click(await screen.findByRole('button', { name: 'Cancel' }));
    expect(screen.getByLabelText('Paste an age or SSH key')).toBeInTheDocument();
  });

  it('says why a file is no key and lets the user choose again', async () => {
    const { api } = await setup();
    api.file = 'C:/keys/team.pub';
    api.answers.push(failure('error.key_public_only'));
    await userEvent.click(button('From a file …'));
    expect(await screen.findByRole('alert')).toHaveTextContent('This is the public key');
    expect(button('From a file …')).toBeEnabled();
  });

  it('chooses the own key and removes one after asking', async () => {
    const { api, dialogs } = await setup([OWN, TEAM]);
    api.answers.push({
      type: 'keysChanged',
      keys: [
        { ...TEAM, origin: 'own' },
        { ...OWN, origin: 'importedAge' },
      ],
    });
    await userEvent.click(button('Use as own'));
    expect(api.commands.at(-1)).toEqual({ type: 'useKey', public: 'age1team' });

    await userEvent.click(button('Remove key'));
    dialogs.current?.answer(false as never);
    expect(api.commands).toHaveLength(1);
    await userEvent.click(button('Remove key'));
    api.answers.push({ type: 'keysChanged', keys: [{ ...TEAM, origin: 'own' }] });
    dialogs.current?.answer(true as never);
    await vi.waitFor(() => expect(screen.getAllByRole('listitem')).toHaveLength(1));
    expect(api.commands.at(-1)).toEqual({ type: 'removeKey', public: 'age1me' });
  });

  it('copies a public key, if there is a clipboard', async () => {
    await setup();
    const writeText = vi.fn(() => Promise.reject(new Error('denied')));
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    await userEvent.click(button('Copy'));
    expect(button('Copy')).toBeInTheDocument();
    writeText.mockResolvedValue(undefined as never);
    await userEvent.click(button('Copy'));
    expect(await screen.findByRole('button', { name: 'Copied' })).toBeInTheDocument();
  });

  it('shows why the keys cannot be read and closes', async () => {
    const api = new FakeApi();
    const keys = new KeysState(api, new Dialogs());
    api.queryAnswers.push({ fail: new Error('no access') });
    await keys.open();
    render(KeysDialog, { keys });
    expect(screen.getByRole('alert')).toHaveTextContent('no access');
    await userEvent.click(button('Close'));
    expect(keys.list).toBeNull();

    api.queryAnswers.push({ type: 'keys', keys: [OWN] });
    await keys.open();
    await userEvent.click(await screen.findByLabelText('Paste an age or SSH key'));
    await userEvent.keyboard('{Escape}');
    expect(keys.list).toBeNull();
  });
});
