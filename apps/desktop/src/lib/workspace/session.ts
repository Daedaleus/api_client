// The open tabs, remembered between starts in the web view's storage:
// saved requests by id (with their draft if it has unsaved changes),
// scratch requests with their draft, and which tab was active. Credentials
// typed literally into a draft are not remembered – only `{{variables}}`.

import type { AuthDraft, HeaderDraft, RequestDraft, VariableDraft } from '../types';
import type { DefaultsDraft, DefaultsPlace } from './defaults-tab.svelte';
import { RequestTab, type SavedRequest } from './request-tab.svelte';
import type { AnyTab } from './tabs.svelte';

/** Version of the stored shape, so a later change can migrate or drop it. */
export const SESSION_VERSION = 1;

/** The page of a collection or folder, with its draft if it has unsaved changes. */
export interface StoredPage extends DefaultsPlace {
  draft: DefaultsDraft | null;
}

/** One remembered tab. */
export interface StoredTab {
  /** The saved request it edits; `null` for a scratch tab. */
  saved: SavedRequest | null;
  /** The draft, if it is a scratch tab or has unsaved changes. */
  draft: RequestDraft | null;
  /** Set for a page; `saved` and `draft` are `null` then. */
  page?: StoredPage;
}

export interface StoredSession {
  version: number;
  tabs: StoredTab[];
  /** Index of the active tab. */
  active: number;
}

/** Header names whose values are credentials. */
const CREDENTIAL_HEADERS = ['authorization', 'proxy-authorization', 'cookie'];

/** `value` if it is only `{{variables}}` (and spaces), else empty. */
function keepTemplate(value: string): string {
  // Spaces only after each `}}` (and once at the start): no run of spaces can
  // be split between two repetitions, so a failing check stays linear.
  return /^\s*(?:\{\{[^{}]+\}\}\s*)*$/.test(value) ? value : '';
}

function withoutSecretAuth(auth: AuthDraft): AuthDraft {
  switch (auth.kind) {
    case 'basic':
      return { ...auth, password: keepTemplate(auth.password) };
    case 'bearer':
      return { ...auth, token: keepTemplate(auth.token) };
    case 'apiKey':
      return { ...auth, value: keepTemplate(auth.value) };
    case 'oauth2':
      return {
        ...auth,
        clientSecret: keepTemplate(auth.clientSecret),
        password: keepTemplate(auth.password),
      };
    case 'digest':
      return { ...auth, password: keepTemplate(auth.password) };
    case 'awsSigV4':
      return {
        ...auth,
        secretAccessKey: keepTemplate(auth.secretAccessKey),
        sessionToken: keepTemplate(auth.sessionToken),
      };
    default:
      return auth;
  }
}

/** `draft` without credentials typed literally (auth, credential headers, secret variables). */
export function withoutCredentials(draft: RequestDraft): RequestDraft {
  return {
    ...draft,
    auth: withoutSecretAuth(draft.auth),
    headers: draft.headers.map((header): HeaderDraft =>
      CREDENTIAL_HEADERS.includes(header.name.trim().toLowerCase())
        ? { ...header, value: keepTemplate(header.value) }
        : header,
    ),
    variables: withoutSecretValues(draft.variables),
  };
}

function withoutSecretValues(variables: VariableDraft[]): VariableDraft[] {
  return variables.map((variable) => (variable.secret ? { ...variable, value: '' } : variable));
}

/** How a tab is remembered. */
function stored(tab: AnyTab): StoredTab {
  const plain = <T>(draft: T) => JSON.parse(JSON.stringify(draft)) as T;
  if (tab instanceof RequestTab) {
    return {
      saved: tab.saved ? { ...tab.saved } : null,
      draft: tab.saved && !tab.dirty ? null : withoutCredentials(plain(tab.draft)),
    };
  }
  const draft = plain(tab.draft);
  draft.auth = withoutSecretAuth(draft.auth);
  draft.variables = withoutSecretValues(draft.variables);
  return { saved: null, draft: null, page: { ...tab.place, draft: tab.dirty ? draft : null } };
}

/** A scratch tab nobody typed into. */
export function isEmptyScratch(tab: AnyTab): boolean {
  if (!(tab instanceof RequestTab) || tab.saved) return false;
  const draft = tab.draft;
  return (
    draft.url === '' &&
    draft.headers.length === 0 &&
    draft.body.kind === 'none' &&
    draft.scripts.preRequest === '' &&
    draft.scripts.postResponse === ''
  );
}

/** What to remember of the open tabs. */
export function sessionOf(tabs: AnyTab[], activeKey: string | null): StoredSession {
  const kept = tabs.filter((tab) => !isEmptyScratch(tab));
  return {
    version: SESSION_VERSION,
    tabs: kept.map(stored),
    active: Math.max(
      0,
      kept.findIndex((tab) => tab.key === activeKey),
    ),
  };
}

/** Whether `value` is a remembered session of this version. */
export function isSession(value: unknown): value is StoredSession {
  if (typeof value !== 'object' || value === null) return false;
  const session = value as Partial<StoredSession>;
  return (
    session.version === SESSION_VERSION &&
    typeof session.active === 'number' &&
    Array.isArray(session.tabs) &&
    session.tabs.every(
      (tab: unknown) =>
        typeof tab === 'object' &&
        tab !== null &&
        'saved' in tab &&
        'draft' in tab &&
        (tab.saved === null ||
          (typeof tab.saved === 'object' &&
            typeof (tab.saved as SavedRequest).collectionId === 'string' &&
            typeof (tab.saved as SavedRequest).requestId === 'string')) &&
        (!('page' in tab) || typeof (tab.page as StoredPage | null)?.itemId === 'string'),
    )
  );
}
