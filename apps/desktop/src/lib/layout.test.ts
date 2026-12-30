import { describe, expect, it } from 'vitest';

import { memoryStorage } from '../test/fake-api';
import { Layout } from './layout.svelte';

describe('Layout', () => {
  it('keeps sizes within their limits and between starts', () => {
    const storage = memoryStorage();
    const layout = new Layout(storage);
    expect(layout.sidebarWidth).toBeNull();
    layout.sidebarWidth = 20;
    layout.requestShare = 99;
    const next = new Layout(storage);
    expect([next.sidebarWidth, next.requestShare]).toEqual([180, 80]);
    next.sidebarWidth = null;
    next.requestShare = null;
    const last = new Layout(storage);
    expect([last.sidebarWidth, last.requestShare]).toEqual([null, null]);
  });

  it('starts as designed if nothing useful is stored', () => {
    for (const stored of ['7', 'null', '{"sidebarWidth": "wide"}']) {
      expect(new Layout(memoryStorage({ layout: stored })).sidebarWidth).toBeNull();
    }
  });
});
