import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import type { BodyView, RunOutcome } from '../../lib/types';
import ResponseViewer from './ResponseViewer.svelte';

function completed(
  body: Partial<BodyView> = {},
  status = 200,
): Extract<RunOutcome, { kind: 'completed' }> {
  return {
    kind: 'completed',
    status,
    reason: status === 200 ? 'OK' : null,
    statusClass: status === 200 ? 'success' : 'clientError',
    elapsedMs: 142,
    sizeBytes: 2048,
    headers: [{ name: 'content-type', value: 'application/json' }],
    body: {
      text: '{\n  "a": 1\n}',
      pretty: true,
      xml: false,
      truncated: false,
      binary: false,
      ...body,
    },
    logs: [],
    scriptError: null,
    tests: [],
    schema: null,
  };
}

describe('ResponseViewer', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('invites to send when there is no response yet', () => {
    render(ResponseViewer, { outcome: null, sending: false });
    expect(screen.getByText('No response yet. Enter a URL and send.')).toBeInTheDocument();
  });

  it('shows status, time, size and body', () => {
    render(ResponseViewer, { outcome: completed(), sending: false });
    expect(screen.getByText(/200\s+OK/)).toBeInTheDocument();
    expect(screen.getByText('142 ms')).toBeInTheDocument();
    expect(screen.getByText('2.0 KB')).toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'Body' })).toHaveTextContent('"a": 1');
  });

  it('shows where the response differs from the description', async () => {
    const finding = { place: '$.id', text: { key: 'schema.missing', args: {} }, count: 3 };
    const schema = { findings: [{ ...finding, hint: false }], more: 0, error: null };
    const { rerender } = render(ResponseViewer, {
      outcome: { ...completed(), schema },
      sending: false,
    });
    const tab = screen.getByRole('tab', { name: /Schema/ });
    expect(tab).toHaveTextContent('Schema 1');
    await userEvent.click(tab);
    expect(screen.getByText('Required field is missing')).toBeInTheDocument();
    expect(screen.getByText('in 3 entries')).toBeInTheDocument();

    // Fields nobody documented leave the response valid.
    const hint = { ...finding, count: 1, hint: true };
    await rerender({
      outcome: { ...completed(), schema: { ...schema, findings: [hint], more: 2 } },
    });
    expect(screen.getByText(/keeps to the OpenAPI description/)).toBeInTheDocument();
    expect(screen.getByText('… and 2 more')).toBeInTheDocument();
    expect(tab).toHaveTextContent('Schema 3');

    await rerender({ outcome: { ...completed(), schema: { ...schema, findings: [] } } });
    expect(tab).toHaveTextContent('Schema ✓');
    const error = { key: 'schema.not_json', args: {} };
    await rerender({ outcome: { ...completed(), schema: { findings: [], more: 0, error } } });
    expect(screen.getByRole('alert')).toBeInTheDocument();
    expect(tab).toHaveTextContent('Schema !');
  });

  it('switches to the headers', async () => {
    render(ResponseViewer, { outcome: completed(), sending: false });
    await userEvent.click(screen.getByRole('tab', { name: /Headers/ }));
    expect(screen.getByRole('tab', { name: /Headers/ })).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByText('application/json')).toBeInTheDocument();
  });

  it('compares with an earlier response or an example', async () => {
    const other = (id: string, text: string, timed: boolean) => ({
      id,
      label: id,
      timed,
      response: { ...completed({ text }), elapsedMs: 99, headers: [{ name: 'etag', value: '1' }] },
    });
    render(ResponseViewer, {
      outcome: completed(),
      sending: false,
      comparables: [
        other('Dev', '{\n  "a": 2\n}', true),
        other('Example', '{\n  "a": 1\n}', false),
      ],
    });
    await userEvent.click(screen.getByRole('tab', { name: 'Compare' }));
    const body = screen.getByRole('region', { name: 'Differences in the body' });
    expect(body).toHaveTextContent('- "a": 2');
    expect(body).toHaveTextContent('+ "a": 1');
    expect(screen.getByText(/99 ms/)).toBeInTheDocument();
    expect(screen.getByText('Differences in the headers: 2')).toBeInTheDocument();

    await userEvent.selectOptions(screen.getByRole('combobox'), 'Example');
    expect(screen.getByText('The body is the same.')).toBeInTheDocument();
    expect(screen.queryByText(/99 ms/)).not.toBeInTheDocument();
  });

  it('says what cannot be compared', async () => {
    const { rerender } = render(ResponseViewer, {
      outcome: completed(),
      sending: false,
      comparables: [],
    });
    await userEvent.click(screen.getByRole('tab', { name: 'Compare' }));
    expect(screen.getByText(/Nothing to compare with yet/)).toBeInTheDocument();
    const other = (body: Partial<BodyView>) => [
      { id: '1', label: 'Dev', timed: true, response: completed(body) },
    ];
    await rerender({ comparables: other({ binary: true }) });
    expect(screen.getByText('Binary content cannot be compared.')).toBeInTheDocument();
    await rerender({ comparables: other({ truncated: true }) });
    expect(screen.getByText(/Only the beginning/)).toBeInTheDocument();
  });

  it('explains empty, binary and truncated bodies', () => {
    const { rerender } = render(ResponseViewer, {
      outcome: completed({ text: '', pretty: false }, 404),
      sending: false,
    });
    expect(screen.getByText('No content.')).toBeInTheDocument();
    expect(screen.getByText('404')).toBeInTheDocument();

    rerender({ outcome: completed({ text: '', binary: true }), sending: false });
    expect(screen.getByText('Binary content (2.0 KB), no preview.')).toBeInTheDocument();

    rerender({ outcome: completed({ text: 'abc', truncated: true }), sending: false });
    expect(screen.getByText('Preview truncated to the first 3 B.')).toBeInTheDocument();
  });

  it('shows why a request failed, in the chosen language', () => {
    i18n.setLocale('de');
    render(ResponseViewer, {
      outcome: { kind: 'failed', error: { key: 'error.timeout', args: {} }, logs: [], tests: [] },
      sending: false,
    });
    expect(screen.getByRole('alert')).toHaveTextContent('Request fehlgeschlagen');
    expect(screen.getByRole('alert')).toHaveTextContent('Zeitüberschreitung');
  });

  it('shows what scripts logged and why the script after the response failed', async () => {
    render(ResponseViewer, {
      outcome: {
        ...completed(),
        logs: ['pre ran', 'status 200'],
        scriptError: { key: 'error.script_post_response', args: { detail: 'Error: boom' } },
      },
      sending: false,
    });
    expect(screen.getByRole('alert')).toHaveTextContent('Post-response script: Error: boom');
    await userEvent.click(screen.getByRole('tab', { name: /Log/ }));
    expect(screen.getByText(/pre ran/)).toHaveTextContent('pre ran status 200');
  });

  it('shows the log of a failed run and no log tab without logs', () => {
    render(ResponseViewer, {
      outcome: {
        kind: 'failed',
        error: { key: 'error.script_pre_request', args: { detail: 'stopped after 5 s' } },
        logs: ['started'],
        tests: [],
      },
      sending: false,
    });
    expect(screen.getByRole('alert')).toHaveTextContent('Pre-request script: stopped after 5 s');
    expect(screen.getByLabelText('Log')).toHaveTextContent('started');
  });

  it('falls back to the body when the log tab disappears', async () => {
    const view = render(ResponseViewer, {
      outcome: { ...completed(), logs: ['x'] },
      sending: false,
    });
    await userEvent.click(screen.getByRole('tab', { name: /Log/ }));
    await view.rerender({ outcome: completed(), sending: false });
    expect(screen.queryByRole('tab', { name: /Log/ })).not.toBeInTheDocument();
    expect(screen.getByRole('tab', { name: 'Body' })).toHaveAttribute('aria-selected', 'true');
  });

  it('lists the tests with what failed and counts them on the tab', async () => {
    render(ResponseViewer, {
      outcome: {
        ...completed(),
        tests: [
          { name: 'status is 200', passed: true, message: null },
          { name: 'has items', passed: false, message: 'expected 0 to be greater than 0' },
        ],
      },
      sending: false,
    });
    const tab = screen.getByRole('tab', { name: /Tests/ });
    expect(tab).toHaveTextContent('1/2');
    await userEvent.click(tab);
    const list = screen.getByRole('list', { name: 'Tests' });
    expect(list).toHaveTextContent('status is 200');
    expect(list).toHaveTextContent('expected 0 to be greater than 0');
    expect(screen.getAllByRole('img', { name: 'failed' })).toHaveLength(1);
    expect(screen.getAllByRole('img', { name: 'passed' })).toHaveLength(1);
  });

  it('shows the tests of a failed run below the error', () => {
    render(ResponseViewer, {
      outcome: {
        kind: 'failed',
        error: { key: 'error.timeout', args: {} },
        logs: [],
        tests: [{ name: 'before', passed: true, message: null }],
      },
      sending: false,
    });
    expect(screen.getByRole('list', { name: 'Tests' })).toHaveTextContent('before');
  });

  it('shows a body with a huge line as plain text', () => {
    const line = 'x'.repeat(30_000);
    render(ResponseViewer, { outcome: completed({ text: line, pretty: false }), sending: false });
    expect(screen.queryByRole('textbox', { name: 'Body' })).not.toBeInTheDocument();
    expect(screen.getByText(line)).toBeInTheDocument();
  });
});
