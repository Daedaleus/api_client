import { Appearance } from '../lib/appearance.svelte';
import type { KeyValueStorage } from '../lib/storage';

/** The appearance on an element of its own, with a system theme tests can switch. */
export function testAppearance(storage: KeyValueStorage | null = null, prefersDark = false) {
  const root = document.createElement('div');
  let changed: () => void = () => {};
  const system = {
    matches: prefersDark,
    addEventListener: (_type: string, listener: unknown) => {
      changed = listener as () => void;
    },
  };
  const appearance = new Appearance(storage, root, system);
  const switchSystem = (dark: boolean) => {
    system.matches = dark;
    changed();
  };
  return { appearance, root, switchSystem };
}
