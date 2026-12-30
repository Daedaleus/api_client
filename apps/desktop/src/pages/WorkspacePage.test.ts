import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '../lib/i18n/i18n.svelte';
import { testAppearance } from '../test/appearance';
import { FakeApi, changed, grpcMethod, memoryStorage, shop } from '../test/fake-api';
import WorkspacePage from './WorkspacePage.svelte';

/** The tabs of open requests (not the sections inside the editor). */
const openTabs = () =>
  within(screen.getByRole('tablist', { name: 'Open requests' })).getAllByRole('tab');

/** The page with `Shop` restored from the last session. */
async function setup() {
  const api = new FakeApi();
  api.answers.push(changed(shop()));
  const storage = memoryStorage({ openCollections: JSON.stringify(['C:\\apis\\shop']) });
  render(WorkspacePage, { api, storage, appearance: testAppearance().appearance });
  await screen.findByText('Health');
  return { api };
}

/** Opens a new, empty request. */
const newTab = () => fireEvent.keyDown(window, { key: 'n', ctrlKey: true });

describe('WorkspacePage', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('shows the restored collection as a tree', async () => {
    await setup();
    const sidebar = screen.getByRole('complementary', { name: 'Collections' });
    expect(within(sidebar).getByText('Shop')).toBeInTheDocument();
    expect(within(sidebar).getByText('Login')).toBeInTheDocument();

    const fold = within(sidebar).getByRole('button', { name: 'Fold or unfold “Auth”' });
    await userEvent.click(fold);
    expect(within(sidebar).queryByText('Login')).not.toBeInTheDocument();
  });

  it('switches and closes tabs with keyboard and mouse', async () => {
    await setup();
    await newTab();
    await newTab();
    expect(openTabs()).toHaveLength(2);
    expect(openTabs()[1]).toHaveAttribute('aria-selected', 'true');
    await fireEvent.keyDown(window, { key: 'Tab', ctrlKey: true });
    expect(openTabs()[0]).toHaveAttribute('aria-selected', 'true');
    await fireEvent(openTabs()[1]!, new MouseEvent('auxclick', { button: 1, bubbles: true }));
    await waitFor(() => expect(openTabs()).toHaveLength(1));
    await fireEvent.contextMenu(openTabs()[0]!);
    expect(screen.getByRole('menuitem', { name: /Close all/ })).toBeInTheDocument();
    await userEvent.keyboard('{Escape}');
    await fireEvent.keyDown(window, { key: 'w', ctrlKey: true });
    await waitFor(() =>
      expect(screen.queryByRole('tablist', { name: 'Open requests' })).not.toBeInTheDocument(),
    );
  });

  it('opens a closed request again with Ctrl+Shift+T', async () => {
    await setup();
    await newTab();
    await userEvent.type(screen.getByRole('textbox', { name: 'URL' }), 'http://localhost');
    await fireEvent.keyDown(window, { key: 'w', ctrlKey: true });
    await fireEvent.keyDown(window, { key: 'T', ctrlKey: true, shiftKey: true });
    expect(await screen.findByRole('textbox', { name: 'URL' })).toHaveValue('http://localhost');
  });

  it('asks before the window closes with an unsaved collection', async () => {
    const api = new FakeApi();
    api.answers.push(changed({ ...shop(), temporary: true }));
    const storage = memoryStorage({ openCollections: JSON.stringify(['C:\\apis\\shop']) });
    render(WorkspacePage, { api, storage, appearance: testAppearance().appearance });
    await screen.findByText('Health');
    const closing = api.close();
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByText('Collection “Shop”')).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Quit anyway' }));
    expect(await closing).toBe(true);
  });

  it('resizes the areas', async () => {
    await setup();
    await newTab();
    const sidebar = screen.getByRole('separator', { name: 'Width of the sidebar' });
    await fireEvent.keyDown(sidebar, { key: 'End' });
    expect(sidebar).toHaveAttribute('aria-valuenow', '640');
    const request = screen.getByRole('separator', { name: 'Height of the request' });
    await fireEvent.keyDown(request, { key: 'Home' });
    expect(request).toHaveAttribute('aria-valuenow', '15');
    await fireEvent.dblClick(request);
    expect(request).not.toHaveAttribute('aria-valuenow');
  });

  it('folds and renames a collection', async () => {
    const { api } = await setup();
    const sidebar = screen.getByRole('complementary', { name: 'Collections' });
    const fold = within(sidebar).getByRole('button', { name: 'Fold or unfold “Shop”' });
    await userEvent.click(fold);
    expect(fold).toHaveAttribute('aria-expanded', 'false');
    expect(within(sidebar).queryByText('Health')).not.toBeInTheDocument();

    // The filter looks into folded collections, too.
    const filter = within(sidebar).getByRole('searchbox');
    await userEvent.type(filter, 'health');
    expect(within(sidebar).getByText('Health')).toBeInTheDocument();
    await userEvent.clear(filter);
    expect(within(sidebar).queryByText('Health')).not.toBeInTheDocument();

    // Its page shows what is in it, and follows the new name.
    await userEvent.click(within(sidebar).getByRole('button', { name: 'Shop' }));
    expect(within(sidebar).getByText('Health')).toBeInTheDocument();
    await userEvent.click(within(sidebar).getByRole('button', { name: 'Actions for “Shop”' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Rename' }));
    api.answers.push(changed({ ...shop(), name: 'Store' }));
    const dialog = await screen.findByRole('dialog');
    const name = within(dialog).getByRole('textbox');
    expect(name).toHaveValue('Shop');
    await userEvent.clear(name);
    await userEvent.type(name, 'Store{Enter}');
    expect(await screen.findByRole('heading', { name: 'Store' })).toBeInTheDocument();
    expect(api.commands.at(-1)).toEqual({
      type: 'renameItem',
      collectionId: 'c1',
      itemId: 'c1',
      name: 'Store',
    });
  });

  it('shows collections and folders as a page, next to the tabs of requests', async () => {
    const { api } = await setup();
    const sidebar = screen.getByRole('complementary', { name: 'Collections' });
    await userEvent.click(screen.getByRole('button', { name: 'GET Health' }));
    await screen.findByLabelText('Name');
    await userEvent.click(within(sidebar).getByRole('button', { name: 'Fold or unfold “Auth”' }));
    await userEvent.click(within(sidebar).getByRole('button', { name: 'Auth' }));
    // Its page, and what is in it.
    expect(screen.getByRole('heading', { name: 'Auth' })).toBeInTheDocument();
    expect(within(sidebar).getByText('Login')).toBeInTheDocument();

    const request = screen.getByRole('tab', { name: 'GET Request r2' });
    await userEvent.click(within(sidebar).getByRole('button', { name: 'Shop' }));
    // The bar stays the same one: it keeps focus and scroll position.
    await userEvent.click(request);
    expect(screen.getByLabelText('Name')).toBeInTheDocument();
    expect(request).toHaveFocus();
    await userEvent.click(within(sidebar).getByRole('button', { name: 'Shop' }));
    expect(screen.getByRole('heading', { name: 'Shop' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('tab', { name: 'Docs' }));
    await userEvent.click(screen.getByRole('button', { name: 'Edit' }));
    await userEvent.type(screen.getByRole('textbox', { name: /Docs|Documentation/ }), 'Hi');
    const tab = screen.getByRole('tab', { name: 'Shop unsaved changes' });
    expect(tab).toHaveAttribute('aria-selected', 'true');
    api.answers.push(changed({ ...shop(), docs: 'Hi' }));
    await fireEvent.keyDown(window, { key: 's', ctrlKey: true });
    await waitFor(() => expect(tab).toHaveAccessibleName('Shop'));
    expect(api.commands.at(-1)).toMatchObject({ type: 'saveDefaults', itemId: 'c1', docs: 'Hi' });
  });

  it('shows the cookies of a request and why they were not kept', async () => {
    const { api } = await setup();
    await userEvent.click(screen.getByRole('button', { name: 'GET Health' }));
    await screen.findByLabelText('Name');
    await userEvent.click(screen.getByRole('tab', { name: 'Settings' }));
    api.queryAnswers.push({ type: 'cookies', cookies: [] });
    await userEvent.click(screen.getByRole('button', { name: 'View cookies …' }));
    expect(api.queries.at(-1)).toEqual({ type: 'cookies', collectionId: 'c1' });
    expect(await screen.findByRole('dialog')).toHaveTextContent('Cookies – Shop');
    await userEvent.click(screen.getByRole('button', { name: 'Close' }));

    // A request outside a collection has a jar of its own.
    await fireEvent.keyDown(window, { key: 'n', ctrlKey: true });
    await waitFor(() => expect(screen.queryByLabelText('Name')).not.toBeInTheDocument());
    await userEvent.click(screen.getByRole('tab', { name: 'Settings' }));
    api.queryAnswers.push({ type: 'cookies', cookies: [] });
    await userEvent.click(screen.getByRole('button', { name: 'View cookies …' }));
    expect(api.queries.at(-1)).toEqual({ type: 'cookies', collectionId: null });
    expect(await screen.findByRole('dialog')).toHaveTextContent('Cookies – no collection');

    api.handler!({
      type: 'cookiesNotKept',
      error: { key: 'error.cookies', args: { detail: 'disk full' } },
    });
    expect(await screen.findByText(/Cookies could not be read or kept: disk full/)).toBeVisible();
  });

  it('opens a request in a tab, edits and saves it with Ctrl+S', async () => {
    const { api } = await setup();
    await userEvent.click(screen.getByRole('button', { name: 'GET Health' }));
    const name = await screen.findByLabelText('Name');
    expect(name).toHaveValue('Request r2');
    expect(screen.getByRole('button', { name: 'GET Health' })).toHaveAttribute(
      'aria-current',
      'page',
    );

    const url = screen.getByLabelText('URL');
    await userEvent.clear(url);
    await userEvent.type(url, 'https://example.com/v2');
    expect(screen.getByRole('img', { name: 'unsaved changes' })).toBeInTheDocument();

    api.answers.push(changed(shop()));
    await fireEvent.keyDown(window, { key: 's', ctrlKey: true });
    await waitFor(() => expect(api.commands.at(-1)?.type).toBe('saveRequest'));
    expect(api.commands.at(-1)).toMatchObject({
      request: { url: 'https://example.com/v2', name: 'Request r2' },
    });
    await waitFor(() =>
      expect(screen.queryByRole('img', { name: 'unsaved changes' })).not.toBeInTheDocument(),
    );
  });

  it('creates a request through the name dialog', async () => {
    const { api } = await setup();
    const sidebar = screen.getByRole('complementary', { name: 'Collections' });
    const collection = within(sidebar).getByRole('region', { name: 'Shop' });
    await userEvent.click(within(collection).getAllByRole('button', { name: 'New request' })[0]!);

    const dialog = await screen.findByRole('dialog', { name: 'New request' });
    api.answers.push(changed(shop(), 'r2'));
    await userEvent.type(within(dialog).getByLabelText('Name'), 'Status{Enter}');
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(api.commands.at(-1)).toEqual({
      type: 'createRequest',
      collectionId: 'c1',
      parentId: 'c1',
      name: 'Status',
    });
  });

  it('confirms before deleting and can be cancelled with Escape', async () => {
    const { api } = await setup();
    await userEvent.click(screen.getByRole('button', { name: 'Actions for “Auth”' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Delete' }));
    const dialog = await screen.findByRole('dialog', { name: 'Delete' });
    expect(dialog).toHaveTextContent('Move folder “Auth” with all its contents to the trash?');
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(api.commands.filter((command) => command.type === 'deleteItem')).toHaveLength(0);
  });

  it('keeps scratch tabs for quick requests', async () => {
    await setup();
    await newTab();
    expect(screen.getByText(/Not saved/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'New tab' }));
    expect(openTabs()).toHaveLength(2);
    await userEvent.click(screen.getAllByRole('button', { name: 'Close tab' })[0]!);
    expect(openTabs()).toHaveLength(1);
  });

  it('opens new requests from the "New" menu and with Ctrl+N', async () => {
    await setup();
    await newTab();
    expect(openTabs()).toHaveLength(1);
    await userEvent.click(screen.getByRole('button', { name: 'New' }));
    await userEvent.click(screen.getByRole('menuitem', { name: /New request/ }));
    expect(openTabs()).toHaveLength(2);
    await fireEvent.keyDown(window, { key: 'n', ctrlKey: true });
    expect(openTabs()).toHaveLength(3);
    await fireEvent.keyDown(window, { key: 'n', ctrlKey: true, shiftKey: true });
    expect(openTabs()).toHaveLength(3);
  });

  it('sends with Ctrl+Enter and focuses the environment with Ctrl+E', async () => {
    const { api } = await setup();
    await userEvent.click(screen.getByRole('button', { name: 'GET Health' }));
    await screen.findByLabelText('Name');
    expect(screen.getByRole('button', { name: 'Send' })).toHaveAttribute(
      'title',
      'Send (Ctrl+Enter)',
    );

    await fireEvent.keyDown(window, { key: 'Enter', ctrlKey: true });
    await waitFor(() => expect(api.commands.at(-1)?.type).toBe('sendRequest'));

    await fireEvent.keyDown(window, { key: 'e', ctrlKey: true });
    expect(screen.getByRole('combobox', { name: 'Environment' })).toHaveFocus();
  });

  it('saves the environments with Ctrl+S in their area', async () => {
    const { api } = await setup();
    const recipients = { own: 'age1me', mine: ['age1me'], recipients: [], sourceLogin: false };
    api.queryAnswers.push(
      { type: 'variableUses', uses: [] },
      { type: 'recipients', recipients },
      { type: 'variableUses', uses: [] },
      { type: 'recipients', recipients },
    );
    const rail = screen.getByRole('navigation', { name: 'Areas' });
    await userEvent.click(within(rail).getByRole('button', { name: 'Environment' }));
    await userEvent.type(await screen.findByLabelText('baseUrl in Dev'), '/v2');
    api.answers.push(changed(shop()));
    await fireEvent.keyDown(window, { key: 's', ctrlKey: true });
    await waitFor(() => expect(api.commands.at(-1)?.type).toBe('saveEnvironment'));
    // Nothing is sent from here.
    const count = api.commands.length;
    await fireEvent.keyDown(window, { key: 'Enter', ctrlKey: true });
    expect(api.commands).toHaveLength(count);
  });

  it('moves a request by dragging it in the tree', async () => {
    const { api } = await setup();
    const health = screen.getByRole('button', { name: 'GET Health' });
    const authRow = screen.getByRole('button', { name: 'Auth' }).closest('.tree-node__row')!;
    await fireEvent.pointerDown(health.closest('.tree-node__row')!, {
      button: 0,
      clientX: 10,
      clientY: 50,
    });
    await fireEvent.pointerMove(window, { clientX: 10, clientY: 20 });
    // Rows have no size in the test DOM: the top of the Auth row, before it.
    await fireEvent.pointerMove(authRow, { clientX: 10, clientY: 0 });
    expect(authRow).toHaveClass('tree-node__row--drop-before');
    api.answers.push(changed(shop()));
    await fireEvent.pointerUp(window);
    // The click that ends the drag does not open the request.
    await fireEvent.click(health);
    await waitFor(() =>
      expect(api.commands.at(-1)).toEqual({
        type: 'moveItem',
        collectionId: 'c1',
        itemId: 'r2',
        parentId: 'c1',
        index: 0,
      }),
    );
    expect(api.queries.filter((query) => query.type === 'request')).toEqual([]);
  });

  it('finds requests with Ctrl+K and filters the tree', async () => {
    const { api } = await setup();
    await fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    const search = await screen.findByRole('combobox', { name: 'Find a request' });
    await userEvent.type(search, 'auth');
    const results = screen.getByRole('listbox');
    expect(
      within(results)
        .getAllByRole('option')
        .map((option) => option.textContent),
    ).toEqual([expect.stringContaining('Login')]);
    await userEvent.type(search, 'xyz');
    expect(screen.getByText('No request found.')).toBeInTheDocument();
    await userEvent.clear(search);
    await userEvent.type(search, 'e');
    await userEvent.keyboard('{ArrowDown}{ArrowUp}{ArrowDown}{Enter}');
    expect(screen.queryByRole('dialog', { name: 'Find a request' })).not.toBeInTheDocument();
    await waitFor(() => expect(api.queries.at(-1)).toMatchObject({ type: 'request' }));

    // Escape and a click outside close it.
    await fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('dialog', { name: 'Find a request' })).not.toBeInTheDocument();

    // The filter keeps matching requests and their folders, unfolded.
    const sidebar = screen.getByRole('complementary', { name: 'Collections' });
    await userEvent.click(within(sidebar).getByRole('button', { name: 'Fold or unfold “Auth”' }));
    expect(within(sidebar).queryByText('Login')).not.toBeInTheDocument();
    await userEvent.type(
      within(sidebar).getByRole('searchbox', { name: 'Filter collections' }),
      'login',
    );
    expect(within(sidebar).getByText('Login')).toBeInTheDocument();
    expect(within(sidebar).queryByText('Health')).not.toBeInTheDocument();
  });

  it('opens a collection folder with its own button', async () => {
    const { api } = await setup();
    api.folder = 'C:\\apis\\billing';
    api.answers.push(changed(shop()));
    await userEvent.click(screen.getByRole('button', { name: 'Open collection …' }));
    await waitFor(() =>
      expect(api.commands.at(-1)).toEqual({ type: 'openCollection', path: api.folder }),
    );
    expect(api.picks.at(-1)?.kind).toBe('folder');
  });

  it('leads to flows, runs, history and settings from the rail', async () => {
    const { api } = await setup();
    const rail = within(screen.getByRole('navigation', { name: 'Areas' }));
    expect(rail.getByRole('button', { name: 'Requests' })).toHaveAttribute('aria-current', 'page');

    api.queryAnswers.push({ type: 'history', entries: [] });
    await userEvent.click(rail.getByRole('button', { name: 'History' }));
    expect(await screen.findByText(/No requests sent yet/)).toBeInTheDocument();
    expect(screen.queryByText('Health')).not.toBeInTheDocument();
    await userEvent.click(rail.getByRole('button', { name: 'Requests' }));
    expect(await screen.findByText('Health')).toBeInTheDocument();

    await userEvent.click(rail.getByRole('button', { name: 'Runs' }));
    expect(await screen.findByRole('heading', { name: 'Run “Shop”' })).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Environment' })).toBeInTheDocument();
    api.answers.push({ type: 'collectionRunStarted', collectionRunId: 3, total: 2 });
    await fireEvent.keyDown(window, { key: 'Enter', ctrlKey: true });
    await waitFor(() => expect(api.commands.at(-1)?.type).toBe('startCollectionRun'));
    api.handler?.({ type: 'collectionRunFinished', collectionRunId: 3, stopped: null });
  });

  it('writes a flow next to the tree and goes back to requests', async () => {
    const { api } = await setup();
    const rail = within(screen.getByRole('navigation', { name: 'Areas' }));
    api.queryAnswers.push(
      { type: 'collection', collection: { ...shop(), flows: ['order'] } },
      { type: 'flow', source: "test('a', async () => {" },
    );
    await userEvent.click(rail.getByRole('button', { name: 'Flows' }));
    expect(await screen.findByRole('textbox', { name: 'Code of the flow' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Send “Health” in the flow' }));
    expect(await screen.findByRole('button', { name: 'order •' })).toBeInTheDocument();
    api.answers.push({ type: 'flowSaved' });
    await fireEvent.keyDown(window, { key: 's', ctrlKey: true });
    await waitFor(() =>
      expect(api.commands.at(-1)).toMatchObject({
        type: 'saveFlow',
        source: `test('a', async () => {\n  await send("Health");`,
      }),
    );
    api.answers.push({ type: 'collectionRunStarted', collectionRunId: 5, total: 1 });
    await fireEvent.keyDown(window, { key: 'Enter', ctrlKey: true });
    await waitFor(() => expect(api.commands.at(-1)?.type).toBe('startFlowRun'));

    await userEvent.click(screen.getByRole('button', { name: 'GET Health' }));
    expect(await screen.findByRole('textbox', { name: 'URL' })).toBeInTheDocument();
  });

  it('shows the environment of the request in front only', async () => {
    await setup();
    await newTab();
    // A scratch tab is in front: no environment applies to it.
    expect(screen.queryByRole('combobox', { name: 'Environment' })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'GET Health' }));
    expect(await screen.findByRole('combobox', { name: 'Environment' })).toBeInTheDocument();
  });

  it('offers the actions of a collection by right click', async () => {
    await setup();
    const sidebar = screen.getByRole('complementary', { name: 'Collections' });
    await fireEvent.contextMenu(within(sidebar).getByText('Shop'));
    const menu = screen.getByRole('menu', { name: 'Actions for “Shop”' });
    await userEvent.click(within(menu).getByRole('menuitem', { name: 'Variables, auth and more' }));
    expect(await screen.findByRole('heading', { name: 'Shop' })).toBeInTheDocument();
  });

  it('connects to a WebSocket and shows its messages', async () => {
    const { api } = await setup();
    await newTab();
    const url = screen.getByRole('textbox', { name: 'URL' });
    await fireEvent.input(url, { target: { value: 'ws://localhost/chat' } });
    expect(screen.getByText(/No messages yet/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Send message' })).toBeDisabled();

    api.answers.push({ type: 'socketOpening', socketId: 3 });
    await userEvent.click(screen.getByRole('button', { name: 'Connect' }));
    api.handler?.({ type: 'socketOpened', socketId: 3 });
    expect(await screen.findByText('Connected for 00:00')).toBeInTheDocument();
    const received = { sent: false, text: 'hello', binary: false, truncated: true, sizeBytes: 9 };
    api.handler?.({ type: 'socketMessage', socketId: 3, message: received });
    const binary = { ...received, text: '', binary: true };
    api.handler?.({ type: 'socketMessage', socketId: 3, message: binary });
    expect(await screen.findByText('hello …')).toBeInTheDocument();
    expect(screen.getByText('Binary message')).toBeInTheDocument();

    api.answers.push({ type: 'socketMessageSent', message: { ...received, sent: true } });
    await userEvent.click(screen.getByRole('button', { name: 'Send message' }));
    expect(await screen.findByText('Sent')).toBeInTheDocument();
    expect(screen.getAllByText('Received')).toHaveLength(2);
    expect(api.commands.at(-1)).toMatchObject({ type: 'sendSocketMessage', socketId: 3 });

    api.answers.push({ type: 'socketClosing' });
    await userEvent.click(screen.getByRole('button', { name: 'Disconnect' }));
    expect(screen.getByRole('button', { name: 'Connect' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Clear' }));
    expect(screen.getByText(/No messages yet/)).toBeInTheDocument();
  });

  it('offers no HTTP method for a gRPC call', async () => {
    await setup();
    await newTab();
    expect(screen.getByRole('combobox', { name: 'Method' })).toBeVisible();
    const url = screen.getByRole('textbox', { name: 'URL' });
    await fireEvent.input(url, { target: { value: 'grpc://localhost/a.B/C' } });
    const picker = screen.getByRole('combobox', { name: 'Method', hidden: true });
    expect(picker.closest('label')).toHaveClass('url-bar__method--hidden');
  });

  it('completes a gRPC request with a method from the list', async () => {
    const { api } = await setup();
    await newTab();
    const url = screen.getByRole('textbox', { name: 'URL' });
    expect(screen.queryByRole('button', { name: 'Methods …' })).not.toBeInTheDocument();
    await fireEvent.input(url, { target: { value: 'grpc://localhost:1' } });
    api.grpcAnswers.push([
      grpcMethod('Get', '{"id": ""}'),
      { ...grpcMethod('List'), givesStream: true },
      { ...grpcMethod('Add'), takesStream: true },
      { ...grpcMethod('Chat'), takesStream: true, givesStream: true },
    ]);
    await userEvent.click(screen.getByRole('button', { name: 'Methods …' }));
    expect(api.grpcRequests[0]).toMatchObject({ url: 'grpc://localhost:1' });
    const panel = within(screen.getByRole('complementary', { name: 'Choose a gRPC method' }));
    expect(await panel.findAllByRole('listitem')).toHaveLength(4);
    for (const text of ['one answer', 'server stream', 'client stream', 'stream both ways']) {
      expect(panel.getByText(text)).toBeVisible();
    }
    expect(panel.getByText('Schema from .proto files')).toBeVisible();

    const field = panel.getByRole('searchbox');
    expect(field).toHaveFocus();
    await userEvent.type(field, 'nope{Enter}');
    expect(panel.getByText('No method found.')).toBeVisible();
    await userEvent.clear(field);
    await userEvent.click(panel.getByRole('button', { name: /^List/ }));
    expect(url).toHaveValue('grpc://localhost:1/shop.Orders/List');
    expect(panel.getByRole('button', { name: /^List/ })).toHaveAttribute('aria-current', 'true');
    // The list stays for the next one.
    await userEvent.type(field, 'get{Enter}');
    expect(url).toHaveValue('grpc://localhost:1/shop.Orders/Get');
    expect(screen.getByRole('tab', { name: 'Body JSON' })).toBeInTheDocument();
  });

  it('tells why there are no gRPC methods', async () => {
    const { api } = await setup();
    await newTab();
    const url = screen.getByRole('textbox', { name: 'URL' });
    await fireEvent.input(url, { target: { value: 'grpc://localhost:1' } });
    api.grpcAnswers.push({ fail: { key: 'error.grpc_schema', args: { detail: 'nothing' } } });
    await userEvent.click(screen.getByRole('button', { name: 'Methods …' }));
    expect(await screen.findByText(/no matching schema .* nothing/)).toBeVisible();
    await userEvent.keyboard('{Escape}');
    expect(
      screen.queryByRole('complementary', { name: 'Choose a gRPC method' }),
    ).not.toBeInTheDocument();
    expect(url).toHaveValue('grpc://localhost:1');
  });

  it('shows load problems and errors of the collection', async () => {
    const api = new FakeApi();
    api.answers.push(
      changed({
        ...shop(),
        problems: [{ key: 'error.store_damaged', args: { path: 'a.toml', detail: 'bad' } }],
      }),
    );
    render(WorkspacePage, {
      appearance: testAppearance().appearance,
      api,
      storage: memoryStorage({ openCollections: JSON.stringify(['x']) }),
    });
    expect(await screen.findByText('Not loaded (1):')).toBeInTheDocument();
    expect(screen.getByText(/“a.toml” is damaged/)).toBeInTheDocument();
  });

  it('load problems go away once the file is repaired', async () => {
    const { api } = await setup();
    const problem = { key: 'error.store_damaged', args: { path: 'a.toml', detail: 'bad' } };
    // The window gets the focus back after the file was damaged elsewhere.
    api.answers.push(changed({ ...shop(), problems: [problem] }));
    await fireEvent.focus(window);
    expect(await screen.findByText('Not loaded (1):')).toBeInTheDocument();

    api.answers.push(changed(shop()));
    await userEvent.click(screen.getByRole('button', { name: 'Reload' }));
    await waitFor(() => expect(screen.queryByText('Not loaded (1):')).not.toBeInTheDocument());
  });

  it('lets error messages be closed', async () => {
    const api = new FakeApi();
    // The remembered collection cannot be opened any more.
    api.answers.push({ fail: { key: 'error.not_a_collection', args: { path: 'C:/gone' } } });
    render(WorkspacePage, {
      appearance: testAppearance().appearance,
      api,
      storage: memoryStorage({ openCollections: JSON.stringify(['C:/gone']) }),
    });
    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent('gone');
    await userEvent.click(screen.getByRole('button', { name: 'Close message' }));
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();

    // The error under the URL closes the same way.
    await newTab();
    api.answers.push({ fail: { key: 'error.url_empty', args: {} } });
    await userEvent.click(screen.getByRole('button', { name: 'Send' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('URL');
    await userEvent.click(screen.getByRole('button', { name: 'Close message' }));
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('shows the start page without an open request', async () => {
    const { api } = await setup();
    expect(await screen.findByRole('heading', { name: /want to send/ })).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'GET Health' }));
    await screen.findByRole('textbox', { name: 'URL' });
    expect(screen.queryByRole('heading', { name: /want to send/ })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Close tab' }));
    expect(screen.getByRole('heading', { name: /want to send/ })).toBeVisible();
    // Nothing to send or save: the shortcuts do nothing.
    const count = api.commands.length;
    await fireEvent.keyDown(window, { key: 'Enter', ctrlKey: true });
    await fireEvent.keyDown(window, { key: 's', ctrlKey: true });
    expect(api.commands).toHaveLength(count);
  });

  it('invites to open a collection when none is open', async () => {
    render(WorkspacePage, {
      api: new FakeApi(),
      storage: null,
      appearance: testAppearance().appearance,
    });
    expect(await screen.findByText(/No collection open yet/)).toBeInTheDocument();
  });
});
