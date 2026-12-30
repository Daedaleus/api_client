import { language } from '@codemirror/language';
import { EditorView } from '@codemirror/view';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import type { BodyDraft } from '../../lib/types';
import BodyEditor from './BodyEditor.svelte';

function setup(initial: BodyDraft, onpickfile?: () => Promise<string | null>) {
  const state = $state<{ body: BodyDraft }>({ body: initial });
  render(BodyEditor, {
    get body() {
      return state.body;
    },
    set body(next) {
      state.body = next;
    },
    onpickfile,
  });
  return state;
}

describe('BodyEditor', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('leaves a text with Windows line breaks alone until it is edited', async () => {
    const content = '{\r\n  "a": 1\r\n}';
    const state = setup({ kind: 'json', content });
    const editor = screen.getByRole('textbox', { name: 'Body' });
    await waitFor(() => expect(editor).toHaveTextContent('"a": 1'));
    expect(state.body).toEqual({ kind: 'json', content });

    const view = EditorView.findFromDOM(editor)!;
    view.dispatch({ changes: { from: 0, insert: ' ' } });
    expect(state.body).toEqual({ kind: 'json', content: ' {\n  "a": 1\n}' });
  });

  it('checks a text that is XML and completes its elements', async () => {
    const state = setup({ kind: 'text', content: '<a><b>1</b></a>' });
    const editor = screen.getByRole('textbox', { name: 'Body' });
    await waitFor(() => expect(editor).toHaveAttribute('aria-invalid', 'false'));
    const view = EditorView.findFromDOM(editor)!;
    view.dispatch({
      changes: { from: 11, insert: '<' },
      selection: { anchor: 12 },
      userEvent: 'input.type',
    });
    expect(state.body).toEqual({ kind: 'text', content: '<a><b>1</b><</a>' });
    expect(await screen.findByText(/^Not valid XML: /)).toBeInTheDocument();
    expect(editor).toHaveAttribute('aria-invalid', 'true');
    expect(await screen.findByRole('option', { name: 'b' })).toBeInTheDocument();

    state.body = { kind: 'text', content: 'no <a> markup' };
    await waitFor(() => expect(screen.queryByText(/^Not valid XML/)).toBeNull());
  });

  it('edits form fields', async () => {
    const state = setup({ kind: 'none' });
    await userEvent.click(screen.getByRole('radio', { name: 'Form' }));
    expect(screen.getByText('No fields.')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Add field' }));
    await userEvent.type(screen.getByLabelText('Field name'), 'q');
    await userEvent.type(screen.getByLabelText('Value'), 'tea');
    expect(state.body).toEqual({
      kind: 'form',
      fields: [{ name: 'q', value: 'tea', enabled: true }],
    });
  });

  it('edits multipart text and file fields, picking files', async () => {
    const pick = vi.fn((): Promise<string | null> => Promise.resolve('C:\\files\\avatar.png'));
    const state = setup({ kind: 'multipart', fields: [] }, pick);
    expect(screen.getByText('No fields.')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Add field' }));
    await userEvent.type(screen.getByLabelText('Field name'), 'avatar');
    expect(screen.queryByRole('button', { name: 'Choose …' })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('checkbox', { name: 'File' }));
    expect(screen.getByLabelText('Value')).toHaveAttribute('placeholder', 'Path of the file');
    await userEvent.click(screen.getByRole('button', { name: 'Choose …' }));
    expect(state.body).toEqual({
      kind: 'multipart',
      fields: [{ name: 'avatar', value: 'C:\\files\\avatar.png', enabled: true, file: true }],
    });

    pick.mockResolvedValueOnce(null);
    await userEvent.click(screen.getByRole('button', { name: 'Choose …' }));
    await userEvent.click(screen.getByRole('checkbox', { name: 'Send' }));
    expect(state.body).toMatchObject({
      fields: [{ value: 'C:\\files\\avatar.png', enabled: false }],
    });
    await userEvent.click(screen.getByRole('button', { name: 'Remove field' }));
    expect(state.body).toEqual({ kind: 'multipart', fields: [] });
  });

  it('takes a file path for a binary body, typed or picked', async () => {
    const pick = vi.fn((): Promise<string | null> => Promise.resolve('/data/payload.bin'));
    const state = setup({ kind: 'binary', file: '' }, pick);
    expect(screen.getByText(/Relative paths start at the collection folder/)).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText('Path'), 'data.bin');
    expect(state.body).toEqual({ kind: 'binary', file: 'data.bin' });
    await userEvent.click(screen.getByRole('button', { name: 'Choose …' }));
    expect(state.body).toEqual({ kind: 'binary', file: '/data/payload.bin' });
    pick.mockResolvedValueOnce(null);
    await userEvent.click(screen.getByRole('button', { name: 'Choose …' }));
    expect(state.body).toEqual({ kind: 'binary', file: '/data/payload.bin' });
  });

  it('colours the syntax and variables of a text body', async () => {
    const state = setup({ kind: 'text', content: '<order id="{{id}}"/>' });
    const content = screen.getByRole('textbox', { name: 'Body' });
    const view = EditorView.findFromDOM(content)!;
    const parser = () => view.state.facet(language)?.name;
    expect(parser()).toBe('xml');
    expect(content.querySelector('.cm-variable')).toHaveTextContent('{{id}}');
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: 'plain' } });
    expect(state.body).toEqual({ kind: 'text', content: 'plain' });
    await waitFor(() => expect(parser()).toBeUndefined());
    expect(content.querySelector('.cm-variable')).toBeNull();
    // Another draft from outside.
    state.body = { kind: 'json', content: '{"a": 1}' };
    await waitFor(() => expect(view.state.doc.toString()).toBe('{"a": 1}'));
    expect(parser()).toBe('json');
  });

  it('edits very long lines as plain text', async () => {
    const state = setup({ kind: 'text', content: 'x'.repeat(30_000) });
    const text = screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'Body' });
    expect(text.tagName).toBe('TEXTAREA');
    await fireEvent.input(text, { target: { value: 'y'.repeat(30_000) } });
    expect(state.body).toEqual({ kind: 'text', content: 'y'.repeat(30_000) });
  });

  it('offers no picker without one', () => {
    setup({ kind: 'binary', file: '' });
    expect(screen.queryByRole('button', { name: 'Choose …' })).not.toBeInTheDocument();
  });

  it('edits a GraphQL query with variables and operation', async () => {
    const state = setup({ kind: 'text', content: '{ tea }' });
    await userEvent.click(screen.getByRole('radio', { name: 'GraphQL' }));
    const editor = (label: string) => EditorView.findFromDOM(screen.getByLabelText(label))!;
    expect(editor('Query').state.doc.toString()).toBe('{ tea }');
    editor('Query').dispatch({ changes: { from: 0, insert: 'query Tea ' } });
    editor('Variables (JSON)').dispatch({ changes: { from: 0, insert: '{oops' } });
    await userEvent.type(screen.getByLabelText('Operation'), 'Tea');
    expect(state.body).toEqual({
      kind: 'graphql',
      query: 'query Tea { tea }',
      variables: '{oops',
      operation: 'Tea',
    });
    expect(screen.getByRole('status')).toHaveTextContent('JSON');
  });
});
