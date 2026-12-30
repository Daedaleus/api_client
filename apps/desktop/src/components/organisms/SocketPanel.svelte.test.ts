import { render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { EditorView } from '@codemirror/view';
import { flushSync, tick } from 'svelte';

import { i18n } from '../../lib/i18n/i18n.svelte';
import type { BodyDraft } from '../../lib/types';
import { SocketConnection } from '../../lib/workspace/socket.svelte';
import SocketPanel from './SocketPanel.svelte';

/** Types `text` at the start of the message. */
function type(text: string) {
  const view = EditorView.findFromDOM(screen.getByRole('textbox', { name: 'Message' }));
  view?.dispatch({ changes: { from: 0, insert: text } });
}

function setup(initial: BodyDraft, connection: SocketConnection | null = null, hub = false) {
  let body = $state(initial);
  render(SocketPanel, {
    connection,
    hub,
    onsend: vi.fn(),
    get body() {
      return body;
    },
    set body(value) {
      body = value;
    },
  });
  return () => $state.snapshot(body);
}

describe('SocketPanel', () => {
  beforeEach(() => i18n.setLocale('en'));
  afterEach(() => vi.useRealTimers());

  it('counts how long the connection is open', async () => {
    vi.useFakeTimers();
    const connection = new SocketConnection();
    setup({ kind: 'none' }, connection);
    expect(screen.getByRole('status')).toHaveTextContent('Connecting');
    connection.handle({ type: 'socketOpened', socketId: 1 });
    flushSync();
    vi.advanceTimersByTime(61_000);
    await tick();
    expect(screen.getByRole('status')).toHaveTextContent('Connected for 01:01');
    connection.handle({ type: 'socketClosed', socketId: 1, code: null, reason: '', error: null });
    await tick();
    expect(screen.getByRole('status')).toHaveTextContent('Not connected');
  });

  it('writes the message into the body of the request', () => {
    const body = setup({ kind: 'none' });
    type('ping');
    expect(body()).toEqual({ kind: 'text', content: 'ping' });
  });

  it('shows how to call a hub and writes JSON', () => {
    const body = setup({ kind: 'none' }, null, true);
    expect(screen.getByText(/Call to the hub, for example \{"target"/)).toBeInTheDocument();
    type('{"target":"Greet"}');
    expect(body()).toEqual({ kind: 'json', content: '{"target":"Greet"}' });
  });

  it('keeps the message JSON', () => {
    const body = setup({ kind: 'json', content: '{}' });
    type(' ');
    expect(body()).toEqual({ kind: 'json', content: ' {}' });
  });

  it('points to the body section for GraphQL', () => {
    setup({ kind: 'graphql', query: '{ me }', variables: '', operation: '' });
    expect(screen.queryByRole('textbox')).toBeNull();
    expect(screen.getByText('The content of “Body” is sent.')).toBeInTheDocument();
  });
});
