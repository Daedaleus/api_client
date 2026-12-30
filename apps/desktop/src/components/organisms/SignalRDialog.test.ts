import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import type { SignalRMessage } from '../../lib/types';
import { Workspace } from '../../lib/workspace/workspace.svelte';
import { FakeApi } from '../../test/fake-api';
import SignalRDialog from './SignalRDialog.svelte';

const messages: SignalRMessage[] = [
  { kind: 'ping', target: null, about: null, content: '{ "type": 6 }' },
  {
    kind: 'invocation',
    target: 'BeginInvokeDotNetFromJS',
    about: 'click',
    content: '{ "eventHandlerId": 3 }',
  },
];

function setup() {
  const api = new FakeApi();
  const workspace = new Workspace(api, null);
  workspace.signalr.open();
  render(SignalRDialog, { signalr: workspace.signalr });
  return { api, signalr: workspace.signalr };
}

describe('SignalRDialog', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('lists the messages of a pasted text and shows the chosen one', async () => {
    const { api } = setup();
    const read = screen.getByRole('button', { name: 'Read' });
    expect(read).toBeDisabled();
    await userEvent.click(screen.getByLabelText('Messages'));
    await userEvent.paste('02 91 06');
    api.queryAnswers.push({ type: 'signalRMessages', messages, unreadBytes: 4 });
    await userEvent.click(read);

    const list = await screen.findByRole('list', { name: 'Messages read' });
    expect(within(list).getAllByRole('button')).toHaveLength(2);
    expect(screen.getByRole('status')).toHaveTextContent('The last 4 bytes');
    const content = () => screen.getByRole('textbox', { name: 'Content of the message' });
    expect(content()).toHaveTextContent('"type": 6');
    const click = within(list).getByRole('button', { name: /Call.*click/ });
    await userEvent.click(click);
    expect(click).toHaveAttribute('aria-current', 'true');
    expect(content()).toHaveTextContent('"eventHandlerId": 3');
  });

  it('says why a text cannot be read and closes', async () => {
    const { api, signalr } = setup();
    await userEvent.click(screen.getByLabelText('Messages'));
    await userEvent.paste('hello!');
    api.queryAnswers.push({ fail: { key: 'error.signalr_encoding', args: {} } });
    await userEvent.click(screen.getByRole('button', { name: 'Read' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('neither hex nor Base64');
    expect(screen.queryByRole('list')).not.toBeInTheDocument();

    await userEvent.keyboard('{Escape}');
    expect(signalr.reading).toBeNull();
    // Nothing is open: nothing to read.
    await signalr.read();
    signalr.open();
    await userEvent.click(await screen.findByRole('button', { name: 'Close' }));
    expect(signalr.reading).toBeNull();
  });
});
