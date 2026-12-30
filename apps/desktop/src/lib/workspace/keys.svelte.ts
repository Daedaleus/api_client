// The user's own keys for secrets, in a dialog: listed by their public keys,
// added from a file or pasted text, chosen as the own one, removed. Changes
// take effect at once. A private key goes to the backend and never comes back.

import type { Api } from '../api';
import { toUserText } from '../errors';
import { i18n } from '../i18n/i18n.svelte';
import type { Command, KeyInput, UserKey, UserText } from '../types';
import type { Dialogs } from './dialogs.svelte';

const PASSPHRASE_NEEDED = 'error.key_passphrase_needed';

export class KeysState {
  /** The keys; `null` while the dialog is closed. */
  list = $state<UserKey[] | null>(null);
  error = $state<UserText | null>(null);
  busy = $state(false);
  /** The private key being pasted. */
  text = $state('');
  passphrase = $state('');
  /** The chosen key file, while it waits for its passphrase. */
  file = $state<string | null>(null);
  /** The key to add is protected: ask for its passphrase. */
  protected = $state(false);

  /** Called after the keys changed. */
  onchanged: () => void = () => {};

  readonly #api: Api;
  readonly #dialogs: Dialogs;

  constructor(api: Api, dialogs: Dialogs) {
    this.#api = api;
    this.#dialogs = dialogs;
  }

  async open(): Promise<void> {
    this.#clear();
    try {
      const result = await this.#api.query({ type: 'keys' });
      if (result.type !== 'keys') throw new Error(`unexpected answer ${result.type}`);
      this.list = result.keys;
    } catch (error) {
      this.list = [];
      this.error = toUserText(error);
    }
  }

  close(): void {
    this.#clear();
    this.list = null;
  }

  /** Lets the user pick a key file and adds it. */
  async addFile(): Promise<void> {
    const path = await this.#api.pickFile({
      title: i18n.t('keys.pick'),
      // Key files have no common extension (`id_ed25519`).
      filters: [{ name: i18n.t('import.filter_all'), extensions: ['*'] }],
    });
    if (!path) return;
    this.#clear();
    this.file = path;
    await this.add();
  }

  /** Adds the chosen file or the pasted key. */
  async add(): Promise<void> {
    const key: KeyInput =
      this.file === null ? { from: 'text', text: this.text } : { from: 'file', path: this.file };
    const passphrase = this.passphrase === '' ? null : this.passphrase;
    const added = await this.#change({ type: 'importKey', key: { key, passphrase } });
    if (added) this.#clear();
    else if (this.error?.key === PASSPHRASE_NEEDED) {
      // A question, not a mistake.
      this.protected = true;
      this.error = null;
    } else if (!this.protected) this.file = null;
  }

  /** Forgets the key being added. */
  discard(): void {
    this.#clear();
  }

  async useAsOwn(key: UserKey): Promise<void> {
    await this.#change({ type: 'useKey', public: key.public });
  }

  /** Removes a key after asking. */
  async remove(key: UserKey): Promise<void> {
    const sure = await this.#dialogs.confirm(
      { key: 'keys.remove', args: {} },
      { key: 'keys.remove_message', args: { key: key.public } },
      { ok: { key: 'keys.remove', args: {} } },
    );
    if (sure) await this.#change({ type: 'removeKey', public: key.public });
  }

  async #change(command: Command): Promise<boolean> {
    this.error = null;
    this.busy = true;
    try {
      const ack = await this.#api.execute(command);
      if (ack.type !== 'keysChanged') throw new Error(`unexpected answer ${ack.type}`);
      this.list = ack.keys;
      this.onchanged();
      return true;
    } catch (error) {
      this.error = toUserText(error);
      return false;
    } finally {
      this.busy = false;
    }
  }

  #clear(): void {
    this.error = null;
    this.text = '';
    this.passphrase = '';
    this.file = null;
    this.protected = false;
  }
}
