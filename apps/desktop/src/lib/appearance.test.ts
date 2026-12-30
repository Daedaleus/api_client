import { describe, expect, it } from 'vitest';

import { memoryStorage } from '../test/fake-api';
import { testAppearance } from '../test/appearance';

describe('Appearance', () => {
  it('follows the system until a theme is chosen', () => {
    const storage = memoryStorage({});
    const { appearance, root, switchSystem } = testAppearance(storage, true);
    expect(root.dataset).toMatchObject({ theme: 'dark', palette: 'cdog' });
    switchSystem(false);
    expect(root.dataset['theme']).toBe('light');

    appearance.setTheme('dark');
    appearance.setPalette('classic');
    expect(root.dataset).toMatchObject({ theme: 'dark', palette: 'classic' });
    switchSystem(false);
    expect(root.dataset['theme']).toBe('dark');

    // The next start.
    expect(testAppearance(storage).root.dataset).toMatchObject({
      theme: 'dark',
      palette: 'classic',
    });
  });

  it('works without storage and ignores unknown values', () => {
    const odd = memoryStorage({ theme: 'pink', palette: '' });
    expect(testAppearance(odd).appearance).toMatchObject({ theme: 'system', palette: 'cdog' });

    const broken = {
      getItem: () => {
        throw new Error('disabled');
      },
      setItem: () => {
        throw new Error('disabled');
      },
    };
    const { appearance, root } = testAppearance(broken);
    appearance.setTheme('dark');
    expect(root.dataset['theme']).toBe('dark');
  });
});
