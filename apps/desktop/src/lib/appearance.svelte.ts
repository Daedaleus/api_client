// Which colours the app uses: a palette, light or dark (or as the system
// says). Remembered in the web view like the language; the design tokens
// react to the attributes set on the root element.

import type { KeyValueStorage } from './storage';

export const THEMES = ['system', 'light', 'dark'] as const;
export type Theme = (typeof THEMES)[number];

/** `cdog` is the default, `classic` the colours before the redesign. */
export const PALETTES = ['cdog', 'classic'] as const;
export type Palette = (typeof PALETTES)[number];

const THEME_KEY = 'theme';
const PALETTE_KEY = 'palette';

/** What the system prefers; a `MediaQueryList` in the app. */
export type DarkQuery = Pick<MediaQueryList, 'matches' | 'addEventListener'>;

function read<T extends string>(
  storage: KeyValueStorage | null,
  key: string,
  known: readonly T[],
  fallback: T,
): T {
  try {
    const value = storage?.getItem(key);
    return known.find((candidate) => candidate === value) ?? fallback;
  } catch {
    return fallback;
  }
}

export class Appearance {
  theme = $state<Theme>('system');
  palette = $state<Palette>('cdog');
  readonly #storage: KeyValueStorage | null;
  readonly #root: HTMLElement;
  readonly #dark: DarkQuery;

  constructor(storage: KeyValueStorage | null, root: HTMLElement, dark: DarkQuery) {
    this.#storage = storage;
    this.#root = root;
    this.#dark = dark;
    this.theme = read(storage, THEME_KEY, THEMES, 'system');
    this.palette = read(storage, PALETTE_KEY, PALETTES, 'cdog');
    dark.addEventListener('change', () => this.#apply());
    this.#apply();
  }

  setTheme(theme: Theme): void {
    this.theme = theme;
    this.#remember(THEME_KEY, theme);
  }

  setPalette(palette: Palette): void {
    this.palette = palette;
    this.#remember(PALETTE_KEY, palette);
  }

  #remember(key: string, value: string): void {
    this.#apply();
    try {
      this.#storage?.setItem(key, value);
    } catch {
      // Not remembered for the next start – still applies now.
    }
  }

  #apply(): void {
    const dark = this.theme === 'dark' || (this.theme === 'system' && this.#dark.matches);
    this.#root.dataset['theme'] = dark ? 'dark' : 'light';
    this.#root.dataset['palette'] = this.palette;
  }
}
