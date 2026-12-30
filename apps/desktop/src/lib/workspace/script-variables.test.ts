import { expect, it, vi } from 'vitest';

import { FakeApi, OK, shop } from '../../test/fake-api';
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

  // The page of a collection or folder comes first.
  workspace.collections.apply({ ...shop(), variables: [row('ofCollection')] });
  workspace.defaults.open('c1', 'c1');
  workspace.tabs.page!.draft.variables.push(row('justAdded'));
  expect(variables()).toEqual(['ofCollection', 'justAdded']);
});

it('request scripts can name what XML responses and examples have', async () => {
  const api = new FakeApi();
  const workspace = new Workspace(api, null);
  const xml = () => workspace.scriptAssist.names!().xml;
  expect(xml()).toEqual([]);

  const bodyOf = (text: string, isXml: boolean) => ({ ...OK.body, text, xml: isXml });
  const example = (text: string, isXml: boolean) => ({
    name: text,
    response: { ...OK, body: bodyOf(text, isXml) },
  });
  workspace.collections.apply(shop());
  await workspace.tabs.openSaved('c1', 'r-login');
  api.queryAnswers.push({
    type: 'examples',
    examples: [example('<b/>', true), example('{}', false)],
  });
  // Asking loads the examples.
  expect(xml()).toEqual([]);
  await vi.waitFor(() => expect(xml()).toEqual(['<b/>']));
  workspace.tabs.active!.outcome = { ...OK, body: bodyOf('<a/>', true) };
  expect(xml()).toEqual(['<a/>', '<b/>']);
});
