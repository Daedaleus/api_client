// WebSocket connections of the tabs: opening, messages in both directions,
// closing. A tab has one connection at a time and keeps its log after it
// closed, until the next one opens.

import type { Api } from '../api';
import { toUserText } from '../errors';
import type { AppEvent, OutgoingRequest, SocketMessage, UserText } from '../types';
import { preview } from '../variables';

/** Older entries of a connection's log are dropped. */
export const MAX_ENTRIES = 1000;

export type SocketStatus = 'connecting' | 'open' | 'closed';

export interface SocketEntry {
  key: number;
  /** When, in milliseconds since 1970. */
  at: number;
  /** A message, or something that happened to the connection. */
  message: SocketMessage | null;
  note: UserText | null;
}

/** What a tab needs for its connection. */
export interface SocketOwner {
  socket: SocketConnection | null;
  error: UserText | null;
}

type SocketEvent = Extract<AppEvent, { socketId: number }>;

/** Whether `url` (its `{{variables}}` filled from `values`) is a WebSocket, also that of a SignalR hub. */
export function isSocketUrl(url: string, values: ReadonlyMap<string, string>): boolean {
  return /^\s*(?:wss?|signalrs?):\/\//i.test(preview(url, values).text);
}

/** Whether `url` (filled likewise) is a SignalR hub. */
export function isHubUrl(url: string, values: ReadonlyMap<string, string>): boolean {
  return /^\s*signalrs?:\/\//i.test(preview(url, values).text);
}

/** Whether `url` (filled likewise) is a gRPC call. */
export function isGrpcUrl(url: string, values: ReadonlyMap<string, string>): boolean {
  return /^\s*grpcs?:\/\//i.test(preview(url, values).text);
}

export class SocketConnection {
  status = $state<SocketStatus>('connecting');
  entries = $state<SocketEntry[]>([]);
  /** Since when it is open, in milliseconds since 1970. */
  openedAt = $state<number | null>(null);
  /** The backend's id, once it has answered. */
  id: number | null = null;
  #nextKey = 1;

  get active(): boolean {
    return this.status !== 'closed';
  }

  add(message: SocketMessage | null, note: UserText | null = null): void {
    this.entries.push({ key: this.#nextKey++, at: Date.now(), message, note });
    if (this.entries.length > MAX_ENTRIES) {
      this.entries.splice(0, this.entries.length - MAX_ENTRIES);
    }
  }

  clear(): void {
    this.entries = [];
  }

  /** Takes over what happened in the backend. */
  handle(event: SocketEvent): void {
    // Given up by the user already.
    if (!this.active) return;
    if (event.type === 'socketMessage') {
      this.add(event.message);
    } else if (event.type === 'socketOpened') {
      this.status = 'open';
      this.openedAt = Date.now();
      this.add(null, { key: 'socket.opened', args: {} });
    } else {
      this.status = 'closed';
      this.add(null, closedNote(event));
    }
  }
}

function closedNote(event: Extract<AppEvent, { type: 'socketClosed' }>): UserText {
  if (event.error) return event.error;
  if (event.code === null) return { key: 'socket.closed', args: {} };
  const detail = [String(event.code), event.reason].filter((part) => part !== '').join(' ');
  return { key: 'socket.closed_with', args: { detail } };
}

export class SocketsState {
  readonly #api: Api;
  /** Connections by the backend's id; never rendered, so not reactive. */
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  readonly #open = new Map<number, SocketConnection>();
  /** Events that arrived before the acknowledgement with their id. */
  #early: SocketEvent[] = [];

  constructor(api: Api) {
    this.#api = api;
  }

  /** Opens a connection for `owner`; what fails at once is its `error`. */
  async open(owner: SocketOwner, request: OutgoingRequest): Promise<void> {
    if (owner.socket?.active) return;
    owner.error = null;
    owner.socket = new SocketConnection();
    // The reactive version of what was just assigned.
    const connection = owner.socket;
    try {
      const ack = await this.#api.execute({ type: 'openSocket', request });
      if (ack.type !== 'socketOpening') throw new Error(`unexpected answer ${ack.type}`);
      connection.id = ack.socketId;
      if (!connection.active) {
        // Closed while waiting for the answer.
        await this.#api.execute({ type: 'closeSocket', socketId: ack.socketId });
        return;
      }
      this.#open.set(ack.socketId, connection);
      const early = this.#early.filter((event) => event.socketId === ack.socketId);
      this.#early = [];
      for (const event of early) this.handle(event);
    } catch (error) {
      connection.status = 'closed';
      owner.error = toUserText(error);
    }
  }

  /** Sends the body of `request` as a message. */
  async send(owner: SocketOwner, request: OutgoingRequest): Promise<void> {
    const connection = owner.socket;
    if (!connection || connection.status !== 'open' || connection.id === null) return;
    owner.error = null;
    try {
      const ack = await this.#api.execute({
        type: 'sendSocketMessage',
        socketId: connection.id,
        request,
      });
      if (ack.type !== 'socketMessageSent') throw new Error(`unexpected answer ${ack.type}`);
      connection.add(ack.message);
    } catch (error) {
      owner.error = toUserText(error);
    }
  }

  /** Closes the connection; the log says so at once. */
  async close(owner: SocketOwner): Promise<void> {
    const connection = owner.socket;
    if (!connection?.active) return;
    connection.status = 'closed';
    connection.add(null, { key: 'socket.closed', args: {} });
    if (connection.id === null) return;
    this.#open.delete(connection.id);
    try {
      await this.#api.execute({ type: 'closeSocket', socketId: connection.id });
    } catch (error) {
      owner.error = toUserText(error);
    }
  }

  handle(event: SocketEvent): void {
    const connection = this.#open.get(event.socketId);
    if (!connection) {
      this.#early.push(event);
      return;
    }
    connection.handle(event);
    if (event.type === 'socketClosed') this.#open.delete(event.socketId);
  }
}
