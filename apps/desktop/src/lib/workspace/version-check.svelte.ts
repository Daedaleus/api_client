// This version of the app and whether there is a newer one. Asked once at
// the start unless switched off in the settings; without an answer (offline,
// a proxy …) nobody is bothered.

import type { Api } from '../api';
import type { KeyValueStorage } from '../storage';
import { readJson, writeJson } from '../storage';
import { toUserText } from '../errors';
import type { UserText, WebPage } from '../types';

const ENABLED_KEY = 'versionCheck';
const DISMISSED_KEY = 'versionDismissed';

export type VersionState = 'unknown' | 'checking' | 'current' | 'newer';

export class VersionCheck {
  /** This version, empty until known. */
  version = $state('');
  enabled = $state(true);
  state = $state<VersionState>('unknown');
  /** The newest version, if it is newer than this one. */
  newest = $state<string | null>(null);
  /** Why a page could not be opened. */
  error = $state<UserText | null>(null);

  #dismissed = $state<string | null>(null);
  readonly #api: Api;
  readonly #storage: KeyValueStorage | null;

  constructor(api: Api, storage: KeyValueStorage | null) {
    this.#api = api;
    this.#storage = storage;
    this.enabled = readJson(storage, ENABLED_KEY, true, (value) => typeof value === 'boolean');
    this.#dismissed = readJson<string | null>(
      storage,
      DISMISSED_KEY,
      null,
      (value) => typeof value === 'string',
    );
  }

  /** The newer version to point out, unless the user has closed the hint for it. */
  get notice(): string | null {
    return this.newest === this.#dismissed ? null : this.newest;
  }

  async start(): Promise<void> {
    try {
      this.version = await this.#api.appVersion();
    } catch {
      // The settings show no version then.
    }
    if (this.enabled) await this.#check();
  }

  setEnabled(enabled: boolean): void {
    this.enabled = enabled;
    writeJson(this.#storage, ENABLED_KEY, enabled);
    if (enabled) {
      void this.#check();
    } else {
      this.state = 'unknown';
      this.newest = null;
    }
  }

  /** Closes the hint; the next version is pointed out again. */
  dismiss(): void {
    this.#dismissed = this.newest;
    writeJson(this.#storage, DISMISSED_KEY, this.newest);
  }

  async open(page: WebPage): Promise<void> {
    this.error = null;
    try {
      await this.#api.openPage(page);
    } catch (error) {
      this.error = toUserText(error);
    }
  }

  async #check(): Promise<void> {
    this.state = 'checking';
    let state: VersionState = 'unknown';
    let newest: string | null = null;
    try {
      newest = await this.#api.checkVersion();
      state = newest === null ? 'current' : 'newer';
    } catch {
      // Offline or blocked: the next start asks again.
    }
    // Switched off meanwhile.
    if (!this.enabled) return;
    this.state = state;
    this.newest = newest;
  }
}
