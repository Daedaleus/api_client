import { expect, it } from 'vitest';

import { FakeApi, shop } from '../../test/fake-api';
import { Workspace } from './workspace.svelte';

const row = (name: string) => ({ name, value: '1', enabled: true, secret: false });

it('request scripts can name the variables of where they belong', () => {
  const workspace = new Workspace(new FakeApi(), null);
  const variables = () => workspace.scriptAssist.names!().variables;
  expect(variables()).toEqual([]);

  // The active tab, here one without a collection.
  workspace.tabs.openScratch();
  workspace.tabs.active!.draft.variables = [row('ofRequest')];
  expect(variables()).toEqual(['ofRequest']);

  // The dialog of a collection or folder comes first.
  workspace.collections.apply({ ...shop(), variables: [row('ofCollection')] });
  workspace.defaults.open('c1', 'c1');
  workspace.defaults.editing!.variables.push(row('justAdded'));
  expect(variables()).toEqual(['ofCollection', 'justAdded']);
});
