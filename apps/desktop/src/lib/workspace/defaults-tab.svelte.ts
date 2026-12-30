// The page of a collection or one of its folders: what it passes on to its
// requests – variables, authentication, scripts, settings – and its docs.

import type {
  AuthDraft,
  CertificateCheckView,
  ScriptsDraft,
  TransportDraft,
  UserText,
  VariableDraft,
} from '../types';

/** What the page edits. */
export interface DefaultsDraft {
  variables: VariableDraft[];
  auth: AuthDraft;
  certificateCheck: CertificateCheckView;
  transport: TransportDraft;
  scripts: ScriptsDraft;
  /** Documentation in Markdown. */
  docs: string;
}

/** Sections of the page. */
export const DEFAULTS_SECTIONS = ['variables', 'auth', 'scripts', 'settings', 'docs'] as const;
export type DefaultsSection = (typeof DEFAULTS_SECTIONS)[number];

/** Names a collection (`itemId` = its id) or a folder in it. */
export interface DefaultsPlace {
  collectionId: string;
  itemId: string;
}

const FIELDS = ['variables', 'auth', 'certificateCheck', 'transport', 'scripts', 'docs'] as const;

function copy({ variables, auth, certificateCheck, transport, scripts, docs }: DefaultsDraft) {
  const draft: DefaultsDraft = { variables, auth, certificateCheck, transport, scripts, docs };
  return JSON.parse(JSON.stringify(draft)) as DefaultsDraft;
}

function same(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

export class DefaultsTab {
  readonly key: string;
  readonly place: DefaultsPlace;
  /** Name of the collection or folder. */
  name = $state('');
  draft: DefaultsDraft = $state()!;
  section = $state<DefaultsSection>('variables');
  /** Why the last save failed. */
  error = $state<UserText | null>(null);
  saving = $state(false);
  /** What is on disk, as far as the page knows. */
  #saved: DefaultsDraft = $state.raw()!;

  constructor(place: DefaultsPlace, target: DefaultsDraft & { name: string }) {
    this.key = `page-${place.collectionId}-${place.itemId}`;
    this.place = place;
    this.name = target.name;
    this.draft = copy(target);
    this.#saved = copy(target);
  }

  /** Whether it is the collection's page (else a folder's). */
  get isCollection(): boolean {
    return this.place.itemId === this.place.collectionId;
  }

  /** Changes that are not on disk yet. */
  get dirty(): boolean {
    return !same(this.draft, this.#saved);
  }

  isFor(collectionId: string, itemId?: string): boolean {
    return (
      this.place.collectionId === collectionId &&
      (itemId === undefined || this.place.itemId === itemId)
    );
  }

  /**
   * `sent` was saved. Secrets in it are stored encrypted; from here on they
   * only show that there is one. What was typed meanwhile stays.
   */
  markSaved(sent: DefaultsDraft): void {
    const saved = copy(sent);
    for (const variable of saved.variables) if (variable.secret) variable.value = '';
    if (same(this.draft.variables, sent.variables)) {
      this.draft.variables = copy(saved).variables;
    }
    this.#saved = saved;
  }

  /** Takes over what changed elsewhere, except where the user has edits. */
  refresh(target: DefaultsDraft & { name: string }): void {
    this.name = target.name;
    const [mine, theirs] = [copy(this.draft), copy(target)];
    for (const field of FIELDS) {
      if (same(mine[field], this.#saved[field]) && !same(mine[field], theirs[field])) {
        Object.assign(this.draft, { [field]: theirs[field] });
      }
    }
    this.#saved = copy(target);
  }
}
