import { describe, expect, it } from 'vitest';

import { memoryStorage } from '../../test/fake-api';
import { Folding } from './folding.svelte';

describe('Folding', () => {
  it('remembers folded collections between starts', () => {
    const storage = memoryStorage();
    const folding = new Folding(storage);
    folding.toggle('c1');
    folding.toggle('c2');
    folding.toggle('c2');
    expect(folding.isFolded('c1')).toBe(true);

    const next = new Folding(storage);
    expect(next.isFolded('c1')).toBe(true);
    expect(next.isFolded('c2')).toBe(false);
    next.unfold('c1');
    next.unfold('c1');
    expect(new Folding(storage).isFolded('c1')).toBe(false);
  });
});
