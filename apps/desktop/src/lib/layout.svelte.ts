// Sizes the user dragged the areas of the window to, remembered between
// starts. `null`: as it was designed.

import { readJson, writeJson, type KeyValueStorage } from './storage';

const LAYOUT_KEY = 'layout';

/** Limits of the sidebar's width in pixels. */
export const SIDEBAR_WIDTH = { min: 180, max: 640 } as const;
/** Limits of the request's share of the height in percent; the rest is the response. */
export const REQUEST_SHARE = { min: 15, max: 80 } as const;

interface Range {
  min: number;
  max: number;
}

interface Stored {
  sidebarWidth: number | null;
  requestShare: number | null;
}

function isStored(value: unknown): value is Stored {
  if (typeof value !== 'object' || value === null) return false;
  const { sidebarWidth, requestShare } = value as Partial<Stored>;
  const isSize = (size: unknown) => size === null || Number.isFinite(size);
  return isSize(sidebarWidth) && isSize(requestShare);
}

/** `value` within the limits. */
export function within(value: number, { min, max }: Range): number {
  return Math.round(Math.min(max, Math.max(min, value)));
}

export class Layout {
  #sizes = $state<Stored>({ sidebarWidth: null, requestShare: null });
  readonly #storage: KeyValueStorage | null;

  constructor(storage: KeyValueStorage | null) {
    this.#storage = storage;
    this.#sizes = readJson(storage, LAYOUT_KEY, this.#sizes, isStored);
  }

  get sidebarWidth(): number | null {
    return this.#sizes.sidebarWidth;
  }

  set sidebarWidth(width: number | null) {
    this.#sizes.sidebarWidth = width === null ? null : within(width, SIDEBAR_WIDTH);
    this.#remember();
  }

  get requestShare(): number | null {
    return this.#sizes.requestShare;
  }

  set requestShare(share: number | null) {
    this.#sizes.requestShare = share === null ? null : within(share, REQUEST_SHARE);
    this.#remember();
  }

  #remember(): void {
    writeJson(this.#storage, LAYOUT_KEY, this.#sizes);
  }
}
