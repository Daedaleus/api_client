// Reading captured SignalR and Blazor messages (dialog).

import type { Api } from '../api';
import { toUserText } from '../errors';
import type { SignalRMessage, UserText } from '../types';

export interface SignalRReading {
  text: string;
  messages: SignalRMessage[];
  /** Which message is shown. */
  shown: number;
  /** Bytes at the end that are no whole message. */
  unreadBytes: number;
  error: UserText | null;
}

export class SignalRState {
  /** The open dialog, if any. */
  reading = $state<SignalRReading | null>(null);

  readonly #api: Api;

  constructor(api: Api) {
    this.#api = api;
  }

  open(): void {
    this.reading = { text: '', messages: [], shown: 0, unreadBytes: 0, error: null };
  }

  close(): void {
    this.reading = null;
  }

  /** Reads the pasted text; what was read before is replaced. */
  async read(): Promise<void> {
    const reading = this.reading;
    if (!reading) return;
    let messages: SignalRMessage[] = [];
    let unreadBytes = 0;
    let error: UserText | null = null;
    try {
      const result = await this.#api.query({ type: 'readSignalR', text: reading.text });
      if (result.type !== 'signalRMessages') throw new Error(`unexpected answer ${result.type}`);
      ({ messages, unreadBytes } = result);
    } catch (failure) {
      error = toUserText(failure);
    }
    Object.assign(reading, { messages, unreadBytes, error, shown: 0 });
  }
}
