import { language } from '@codemirror/language';
import { EditorView } from '@codemirror/view';
import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import type { BodyView } from '../../lib/types';
import ResponseBody from './ResponseBody.svelte';

const JSON_BODY: BodyView = {
  text: JSON.stringify({ items: [{ id: 1 }, { id: 2 }], name: 'shop' }, null, 2),
  pretty: true,
  xml: false,
  truncated: false,
  binary: false,
};

function clipboard() {
  const writeText = vi.fn(() => Promise.resolve());
  Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
  return writeText;
}

describe('ResponseBody', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('filters JSON and copies the result', async () => {
    const writeText = clipboard();
    render(ResponseBody, { body: JSON_BODY, sizeBytes: 50 });
    const filter = screen.getByRole('searchbox', { name: 'Filter JSON' });
    await userEvent.type(filter, '$.items[[*].id');
    await userEvent.click(screen.getByRole('button', { name: 'Copy result' }));
    expect(writeText).toHaveBeenCalledWith('[\n  1,\n  2\n]');
    expect(screen.getByRole('button', { name: 'Copied' })).toBeInTheDocument();

    await userEvent.clear(filter);
    await userEvent.type(filter, '$.name');
    // Still "Copied" from before (for two seconds).
    await userEvent.click(screen.getByRole('button', { name: /Copy result|Copied/ }));
    expect(writeText).toHaveBeenLastCalledWith('"shop"');

    await userEvent.clear(filter);
    await userEvent.type(filter, '$.missing');
    expect(screen.getByRole('status')).toHaveTextContent('Nothing found.');
    await userEvent.click(screen.getByRole('button', { name: /Copy body|Copied/ }));
    expect(writeText).toHaveBeenLastCalledWith(JSON_BODY.text);

    await userEvent.clear(filter);
    await userEvent.type(filter, 'items');
    expect(screen.getByRole('status')).toHaveTextContent('A JSONPath starts with $.');
  });

  it('offers a chosen value of XML', async () => {
    const onscript = vi.fn();
    const text = '<Order>\n  <price>7</price>\n</Order>';
    const body = { ...JSON_BODY, pretty: false, xml: true, text };
    render(ResponseBody, { body, sizeBytes: 50, onscript });
    expect(screen.queryByRole('searchbox')).toBeNull();
    const view = EditorView.findFromDOM(screen.getByRole('textbox', { name: 'Body' }))!;
    view.dispatch({ selection: { anchor: text.indexOf('7') } });
    const chosen = await screen.findByRole('group', { name: 'Chosen value' });
    expect(chosen).toHaveTextContent('/Order/price 7');
    await userEvent.click(screen.getByRole('button', { name: 'Check in a test' }));
    expect(onscript).toHaveBeenCalledWith(
      expect.stringContaining("find('/Order/price')?.text).toBe('7');"),
    );
  });

  it('offers a chosen value as test, variable and path', async () => {
    const writeText = clipboard();
    const onscript = vi.fn();
    const result = render(ResponseBody, { body: JSON_BODY, sizeBytes: 50, onscript });
    expect(screen.queryByRole('group', { name: 'Chosen value' })).toBeNull();
    const place = (part: string) => {
      const view = EditorView.findFromDOM(screen.getByRole('textbox', { name: 'Body' }))!;
      view.dispatch({ selection: { anchor: view.state.doc.toString().indexOf(part) } });
    };
    place('2');
    const chosen = await screen.findByRole('group', { name: 'Chosen value' });
    expect(chosen).toHaveTextContent('$.items[1].id 2');
    await userEvent.click(screen.getByRole('button', { name: 'Check in a test' }));
    expect(onscript).toHaveBeenLastCalledWith(expect.stringContaining('items[1].id).toBe(2);'));
    expect(screen.getByRole('status')).toHaveTextContent('Test added');
    await userEvent.click(screen.getByRole('button', { name: 'Keep as variable' }));
    expect(onscript).toHaveBeenLastCalledWith("env.set('id', res.json().items[1].id);");
    await userEvent.click(screen.getByRole('button', { name: 'Copy path' }));
    expect(writeText).toHaveBeenLastCalledWith('$.items[1].id');
    expect(screen.getByRole('status')).toHaveTextContent('Path copied');

    place('"shop"');
    await waitFor(() => expect(screen.queryByRole('status')).toBeNull());
    writeText.mockRejectedValueOnce(new Error('denied'));
    await userEvent.click(screen.getByRole('button', { name: 'Copy path' }));
    expect(screen.queryByRole('status')).toBeNull();

    // The result of a filter does not tell where a value is from.
    await userEvent.type(screen.getByRole('searchbox', { name: 'Filter JSON' }), '$.name');
    await waitFor(() => expect(screen.queryByRole('group', { name: 'Chosen value' })).toBeNull());

    // Without a script only the path; nothing for a shortened body.
    result.unmount();
    const other = render(ResponseBody, { body: JSON_BODY, sizeBytes: 50 });
    place('"shop"');
    await screen.findByRole('group', { name: 'Chosen value' });
    expect(screen.queryByRole('button', { name: 'Check in a test' })).toBeNull();
    other.unmount();
    render(ResponseBody, { body: { ...JSON_BODY, truncated: true }, sizeBytes: 50 });
    place('"shop"');
    await Promise.resolve();
    expect(screen.queryByRole('group', { name: 'Chosen value' })).toBeNull();
  });

  it('colours the body by its content type', () => {
    render(ResponseBody, {
      body: {
        text: '<p class="a">hi</p>',
        pretty: false,
        xml: false,
        truncated: false,
        binary: false,
      },
      sizeBytes: 20,
      contentType: 'text/html; charset=utf-8',
    });
    const view = EditorView.findFromDOM(screen.getByRole('textbox', { name: 'Body' }))!;
    expect(view.state.facet(language)?.name).toBe('html');
  });

  it('says when a shortened body cannot be filtered', async () => {
    render(ResponseBody, {
      body: { text: '{"items": [1, 2', pretty: true, xml: false, truncated: true, binary: false },
      sizeBytes: 9000,
    });
    await userEvent.type(screen.getByRole('searchbox', { name: 'Filter JSON' }), '$.items');
    expect(screen.getByRole('status')).toHaveTextContent('no complete JSON');
  });

  it('saves any body, also binary ones; copies only text', async () => {
    const writeText = clipboard();
    writeText.mockRejectedValueOnce(new Error('denied'));
    const onsave = vi.fn();
    const { unmount } = render(ResponseBody, {
      body: { text: '', pretty: false, xml: false, truncated: false, binary: true },
      sizeBytes: 2048,
      onsave,
    });
    expect(screen.queryByRole('searchbox')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Copy body' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Save …' }));
    expect(onsave).toHaveBeenCalledOnce();
    unmount();

    render(ResponseBody, {
      body: { text: 'plain', pretty: false, xml: false, truncated: false, binary: false },
      sizeBytes: 5,
    });
    expect(screen.queryByRole('button', { name: 'Save …' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Copy body' }));
    expect(screen.getByRole('button', { name: 'Copy body' })).toBeInTheDocument();
  });
});
