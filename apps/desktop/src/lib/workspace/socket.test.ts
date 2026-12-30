import { beforeEach, describe, expect, it } from 'vitest';

import { FakeApi } from '../../test/fake-api';
import type { SocketMessage } from '../types';
import { MAX_ENTRIES, SocketConnection, isGrpcUrl, isHubUrl, isSocketUrl } from './socket.svelte';
import { TabsState } from './tabs.svelte';

const message = (text: string, sent = false): SocketMessage => ({
  sent,
  text,
  binary: false,
  truncated: false,
  sizeBytes: text.length,
});

describe('isSocketUrl', () => {
  it('looks at the URL with its variables', () => {
    const values = new Map([['base', 'wss://example.com']]);
    expect(isSocketUrl('{{base}}/chat', values)).toBe(true);
    expect(isSocketUrl(' WS://localhost', values)).toBe(true);
    expect(isSocketUrl('{{base}}/chat', new Map())).toBe(false);
    expect(isSocketUrl('https://ws://', values)).toBe(false);
  });
});

describe('isHubUrl', () => {
  it('tells hubs from other WebSockets', () => {
    const values = new Map([['base', 'signalrs://example.com']]);
    expect(isHubUrl('{{base}}/chat', values)).toBe(true);
    expect(isSocketUrl('{{base}}/chat', values)).toBe(true);
    expect(isHubUrl('signalr://localhost', values)).toBe(true);
    expect(isHubUrl('wss://localhost', values)).toBe(false);
  });
});

describe('isGrpcUrl', () => {
  it('looks at the URL with its variables', () => {
    const values = new Map([['base', 'grpcs://example.com']]);
    expect(isGrpcUrl('{{base}}/a.B/C', values)).toBe(true);
    expect(isGrpcUrl('grpc://localhost/a.B/C', values)).toBe(true);
    expect(isGrpcUrl('http://localhost', values)).toBe(false);
  });
});

describe('WebSocket of a tab', () => {
  let api: FakeApi;
  let tabs: TabsState;

  beforeEach(() => {
    api = new FakeApi();
    tabs = new TabsState(api);
    tabs.openScratch();
  });

  /** The first tab with an open connection of id 7. */
  async function connected() {
    const tab = tabs.active!;
    api.answers.push({ type: 'socketOpening', socketId: 7 });
    await tabs.sockets.open(tab, tabs.outgoing(tab));
    tabs.handle({ type: 'socketOpened', socketId: 7 });
    return tab;
  }

  const log = (connection: SocketConnection | null) =>
    connection?.entries.map((entry) => entry.message?.text ?? entry.note?.key);

  it('logs messages in both directions until the server closes', async () => {
    const tab = await connected();
    expect(tab.socket?.status).toBe('open');
    api.answers.push({ type: 'socketMessageSent', message: message('hi', true) });
    await tabs.sockets.send(tab, tabs.outgoing(tab));
    tabs.handle({ type: 'socketMessage', socketId: 7, message: message('hello') });
    tabs.handle({
      type: 'socketClosed',
      socketId: 7,
      code: 1001,
      reason: 'restart',
      error: null,
    });
    expect(tab.socket?.status).toBe('closed');
    expect(log(tab.socket)).toEqual(['socket.opened', 'hi', 'hello', 'socket.closed_with']);
    expect(tab.socket?.entries.at(-1)?.note?.args.detail).toBe('1001 restart');
    // Nothing can be sent any more.
    await tabs.sockets.send(tab, tabs.outgoing(tab));
    expect(api.commands).toHaveLength(2);
    tab.socket?.clear();
    expect(tab.socket?.entries).toEqual([]);
  });

  it('takes events that arrive before the acknowledgement', async () => {
    const tab = tabs.active!;
    const error = { key: 'error.connect', args: { detail: 'refused' } };
    tabs.handle({ type: 'socketClosed', socketId: 7, code: null, reason: '', error });
    api.answers.push({ type: 'socketOpening', socketId: 7 });
    await tabs.sockets.open(tab, tabs.outgoing(tab));
    expect(tab.socket?.status).toBe('closed');
    expect(log(tab.socket)).toEqual(['error.connect']);
  });

  it('closes with the user or the tab, also while connecting', async () => {
    const tab = await connected();
    // One connection at a time.
    await tabs.sockets.open(tab, tabs.outgoing(tab));
    expect(api.commands).toHaveLength(1);
    api.answers.push({ type: 'socketClosing' });
    tabs.close(tab.key);
    expect(tab.socket?.status).toBe('closed');
    expect(api.commands.at(-1)).toEqual({ type: 'closeSocket', socketId: 7 });

    const next = tabs.openScratch();
    api.answers.push({ type: 'socketOpening', socketId: 8 }, { type: 'socketClosing' });
    const opening = tabs.sockets.open(next, tabs.outgoing(next));
    await tabs.sockets.close(next);
    await opening;
    expect(api.commands.at(-1)).toEqual({ type: 'closeSocket', socketId: 8 });
    tabs.handle({ type: 'socketClosed', socketId: 8, code: null, reason: '', error: null });
    expect(log(next.socket)).toEqual(['socket.closed']);
  });

  it('shows what fails', async () => {
    const tab = tabs.active!;
    const fail = { fail: { key: 'error.url_scheme', args: {} } };
    api.answers.push(fail);
    await tabs.sockets.open(tab, tabs.outgoing(tab));
    expect(tab.error?.key).toBe('error.url_scheme');
    expect(tab.socket?.status).toBe('closed');

    await connected();
    expect(tab.error).toBeNull();
    api.answers.push(fail, fail);
    await tabs.sockets.send(tab, tabs.outgoing(tab));
    expect(tab.error).not.toBeNull();
    tab.error = null;
    await tabs.sockets.close(tab);
    expect(tab.error).not.toBeNull();
  });

  it('drops the oldest entries of a long log', () => {
    const connection = new SocketConnection();
    for (let index = 0; index <= MAX_ENTRIES; index++) connection.add(message(String(index)));
    connection.handle({ type: 'socketClosed', socketId: 1, code: null, reason: '', error: null });
    expect(connection.entries).toHaveLength(MAX_ENTRIES);
    expect(connection.entries[0]?.message?.text).toBe('2');
    expect(connection.entries.at(-1)?.note?.key).toBe('socket.closed');
  });
});
