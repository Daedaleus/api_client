// cURL: a tab's request as a command (export) and a pasted command as a new
// tab (import, through a dialog).

import type { Api } from '../api';
import { toUserText } from '../errors';
import type { OutgoingRequest, SnippetLanguage, UserText } from '../types';
import { RequestTab } from './request-tab.svelte';
import type { TabsState } from './tabs.svelte';

/** The import dialog: the pasted text and why it could not be read. */
export interface CurlImport {
  text: string;
  error: UserText | null;
}

export class CurlState {
  /** The open import dialog, if any. */
  importing = $state<CurlImport | null>(null);
  /** Why the command pasted on the start page could not be read. */
  pasteError = $state<UserText | null>(null);

  readonly #api: Api;
  readonly #tabs: TabsState;

  constructor(api: Api, tabs: TabsState) {
    this.#api = api;
    this.#tabs = tabs;
  }

  /** The command for `request`; `null` (and the tab's error set) on failure. */
  async command(tab: RequestTab, request: OutgoingRequest): Promise<string | null> {
    tab.error = null;
    try {
      const result = await this.#api.query({ type: 'curl', ...request });
      if (result.type !== 'curl') throw new Error(`unexpected answer ${result.type}`);
      return result.command;
    } catch (error) {
      tab.error = toUserText(error);
      return null;
    }
  }

  /** Code that sends `request` in `language`; `null` (and the tab's error set) on failure. */
  async snippet(
    tab: RequestTab,
    request: OutgoingRequest,
    language: SnippetLanguage,
  ): Promise<string | null> {
    tab.error = null;
    try {
      const result = await this.#api.query({ type: 'snippet', language, ...request });
      if (result.type !== 'snippet') throw new Error(`unexpected answer ${result.type}`);
      return result.code;
    } catch (error) {
      tab.error = toUserText(error);
      return null;
    }
  }

  openImport(): void {
    this.importing = { text: '', error: null };
  }

  closeImport(): void {
    this.importing = null;
  }

  /** Opens the pasted command as a new tab; the dialog stays open on errors. */
  async import(): Promise<void> {
    const importing = this.importing;
    if (!importing) return;
    importing.error = await this.#open(importing.text);
    if (importing.error === null) this.importing = null;
  }

  /** The same for a command pasted on the start page. */
  async paste(text: string): Promise<void> {
    this.pasteError = await this.#open(text);
  }

  /** Opens the command `text` as a new tab; resolves to why it could not be read. */
  async #open(text: string): Promise<UserText | null> {
    try {
      const result = await this.#api.query({ type: 'parseCurl', text });
      if (result.type !== 'parsedCurl') throw new Error(`unexpected answer ${result.type}`);
      const tab = new RequestTab(result.request, null);
      if (result.ignored.length > 0) {
        tab.notice = { key: 'curl.ignored', args: { options: result.ignored.join(' ') } };
      }
      this.#tabs.add(tab);
      return null;
    } catch (error) {
      return toUserText(error);
    }
  }
}
