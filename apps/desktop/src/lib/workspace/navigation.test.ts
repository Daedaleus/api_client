import { describe, expect, it } from 'vitest';

import { FakeApi, shop } from '../../test/fake-api';
import { Workspace } from './workspace.svelte';

/** A workspace with the collections `c1` and `c2`. */
function setup() {
  const workspace = new Workspace(new FakeApi(), null);
  workspace.collections.apply(shop());
  workspace.collections.apply({ ...shop(), id: 'c2', name: 'Bank' });
  return workspace;
}

describe('Navigation', () => {
  it('is about the first collection, or the one of the tab in front', async () => {
    const { navigation, tabs } = setup();
    expect(navigation.current?.id).toBe('c1');
    await tabs.openSaved('c2', 'r2');
    expect(navigation.current?.id).toBe('c2');
    navigation.choose('c1');
    expect(navigation.current?.id).toBe('c1');
  });

  it('moves on with the tab only while one collection is chosen', async () => {
    const { navigation, tabs } = setup();
    await tabs.openSaved('c2', 'r2');
    navigation.follow(tabs.active);
    expect(navigation.chosen).toBeNull();
    navigation.choose('c1');
    navigation.follow(null);
    expect(navigation.chosen).toBe('c1');
    navigation.follow(tabs.active);
    expect(navigation.chosen).toBe('c2');
  });

  it('shows all collections again once the chosen one is closed', async () => {
    const { navigation, collections } = setup();
    navigation.choose('c2');
    await collections.close('c2');
    expect(navigation.chosen).toBeNull();
    expect(navigation.shown.map(({ id }) => id)).toEqual(['c1']);
  });
});
