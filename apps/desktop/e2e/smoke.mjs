// End-to-end smoke test of the release build (Windows and Linux).
//
// Starts the real program, runs JavaScript in its window and checks what the
// user sees. How the window is reached differs per system (drivers/): the
// Chrome DevTools Protocol of WebView2 on Windows, tauri-driver (WebDriver)
// with WebKitGTK on Linux. The scenario below is the same for both:
//   1. a request to a local test server shows status and formatted body,
//   2. a request to a closed port shows a failure message,
//   3. a collection (copy of the storage test fixture) opens as a tree; a
//      request in it is edited, saved to its file and sent,
//   4. the same request as POST with a header and a JSON body: saved to the
//      file and received by the server exactly as entered,
//   5. with the collection's environment chosen, `{{baseUrl}}` in the URL is
//      previewed and resolved when sending,
//   6. a secret variable: saved encrypted (never in plain text on disk or in
//      the window), masked in the preview and resolved when sending,
//   7. a team member added as recipient: the list is saved, the secrets are
//      re-encrypted and still work for the user,
//   8. a collection variable is saved and used; a request variable of the
//      same name overrides it,
//   9. bearer auth with the secret as token is sent; set on the collection,
//      the request inherits it; with OAuth 2 client credentials the token is
//      fetched once from the token URL and sent; with the authorization code
//      the (fake) browser signs in once with PKCE and the token is sent,
//  10. a multipart upload and a binary body read a file relative to the
//      collection folder,
//  11. switching the certificate check off shows a warning and is saved,
//  12. a pasted cURL command (chosen in the "New" menu's import submenu)
//      opens as a new tab and is sent; a request is copied as a cURL command,
//  13. a Postman export, an OpenAPI description and a Bruno collection are
//      imported as new collections on disk (through the real IPC command: native file
//      dialogs cannot be driven from here), Postman scripts taken over; an
//      import without a folder stays
//      unsaved until "save as" moves it; a description from a URL gets its
//      relative server resolved,
//  14. large JSON responses (0.9 MB shown formatted, 10 MB shown truncated)
//      appear in time without blocking the window for long,
//  15. scripts: the pre-request script sets a header and a variable used in
//      the URL, the post-response script logs and sets a variable for the
//      next request and runs tests (one failing on purpose), a syntax error
//      is marked while the checker starts, a syntax error
//      stops the request and names its line, as does an error while running,
//  16. Ctrl+Enter sends from the script editor, Ctrl+E focuses the
//      environment picker,
//  17. a pre-request script of the collection is saved and runs before
//      sending,
//  18. sent requests are in the history (secrets masked) and open as a tab,
//  19. a path variable is filled in from the params table and a query
//      parameter switched off there is not sent,
//  20. a request is duplicated and the copy moved into a folder,
//  21. the open tabs are remembered for the next start (without secrets),
//  22. Ctrl+K finds a request and opens it,
//  23. typing {{ in the URL suggests the variables that apply,
//  24. redirects are followed unless the request settings say otherwise,
//  25. theme and colours can be chosen; a proxy set in the app settings is saved and carries the requests,
//  26. a folder runs twice in the collection runner and a result opens as
//      a tab,
//  27. the collection is exported as Playwright tests without its secret
//      (through the real IPC command),
//  28. a flow is created, run and shown with its timeline,
//  29. a cookie of a request without a collection is shown in the cookie
//      manager and kept encrypted for the next start,
//  33. a value is added in the table of environments and saved to its file;
//      an environment below "Dev" takes over its variables when sending,
//      two roles get the same requests compared, the statuses are recorded,
//      several values are tried at a place of a request,
//  34. a value clicked in a response becomes a test that passes on the next send,
//  35. a newer version is pointed out and its page opens in the browser,
// and the program is still running after each send.
//
// Usage: node e2e/smoke.mjs [path to the program]   (mise run e2e)
// No network access beyond 127.0.0.1; ends within TIMEOUT_MS.
//
// CI runs it on Linux only: on GitHub's Windows runner the DevTools port
// never opens, so run it locally on Windows.
//
// The program gets its own temporary folders for web view data, settings and
// history, and its own key file for secrets: the user's data and key are
// never touched, and the app may be open on the same machine.

import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { createHash } from 'node:crypto';
import http from 'node:http';
import http2 from 'node:http2';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { freePort, sleep } from './drivers/util.mjs';

const TIMEOUT_MS = 180_000;
const WINDOWS = process.platform === 'win32';
/** How the window is reached, per system. */
const DRIVERS = { win32: './drivers/devtools.mjs', linux: './drivers/webdriver.mjs' };
if (!(process.platform in DRIVERS)) {
  console.log('The end-to-end smoke test runs on Windows and Linux only for now.');
  process.exit(0);
}
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const program =
  process.argv[2] ?? path.join(ROOT, 'target', 'release', WINDOWS ? 'cdog.exe' : 'cdog');

const steps = [];
/** stdout and stderr of the program, shown when the test fails. */
let output = '';
const webviewData = mkdtempSync(path.join(os.tmpdir(), 'cdog-e2e-'));
/** A copy of the example collection the test may change. */
const collections = mkdtempSync(path.join(os.tmpdir(), 'cdog-e2e-collection-'));
const collectionDir = path.join(collections, 'shop-api');
cpSync(path.join(ROOT, 'crates/cdog_storage/src/tests/fixtures/shop-api'), collectionDir, {
  recursive: true,
});
/** The running program and its window (drivers/). */
let driver;
let server;

const deadline = setTimeout(() => finish(`timed out after ${TIMEOUT_MS / 1000} s`), TIMEOUT_MS);

function finish(failure) {
  clearTimeout(deadline);
  for (const step of steps) console.log(`  ✓ ${step}`);
  if (failure) {
    console.log(`  ✗ ${failure}`);
    if (output.trim()) console.log(`--- program output ---\n${output.slice(-4000)}`);
  }
  driver?.stop();
  server?.close();
  // WebView2 may hold files a moment longer; leftovers in %TEMP% are harmless.
  rmSync(webviewData, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  rmSync(collections, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  console.log(failure ? 'E2E smoke test FAILED' : 'E2E smoke test passed');
  process.exit(failure ? 1 : 0);
}

function check(condition, message) {
  if (!condition) finish(message);
  steps.push(message);
}

// --- Local test server -----------------------------------------------------

/** Token requests (OAuth 2) received: Authorization header and form body. */
/** A description that gets a newer version during the test. */
let changingSpec = {
  openapi: '3.0.4',
  info: { title: 'Changing API', description: 'Version 1.' },
  servers: [{ url: '/api' }],
  paths: {
    '/orders': {
      post: {
        summary: 'Create order',
        description: 'Creates it.\n\n- fast\n- safe',
        parameters: [{ name: 'X-Tenant', in: 'header', required: true, example: 'a' }],
        requestBody: { content: { 'application/json': { example: { item: 1, note: 'ä' } } } },
      },
    },
    '/orders/{id}': { get: { summary: 'Get order' } },
  },
};
/** What `/spec/private.json` wants: reader / e2e-only. */
const SPEC_LOGIN = `Basic ${Buffer.from('reader:e2e-only').toString('base64')}`;
const tokenRequests = [];
/** Sign-in pages (OAuth 2 authorization code) opened, as query parameters. */
const signIns = [];

/** A JSON array of about `bytes` bytes (spike S3: large responses). */
function largeJson(bytes) {
  const item = (id) =>
    JSON.stringify({
      id,
      name: `Product ${id}`,
      price: id / 100,
      tags: ['a', 'b'],
      stock: { eu: id % 7, us: id % 11 },
    });
  const items = [];
  let size = 2;
  for (let id = 0; size < bytes; id++) {
    const next = item(id);
    items.push(next);
    size += next.length + 1;
  }
  return `[${items.join(',')}]`;
}
const largeBodies = { '/large/0.9': largeJson(900_000), '/large/10': largeJson(10_000_000) };

let releasePageOpened = false;

server = http.createServer((request, response) => {
  // Also a proxy (step 25): a request in absolute form is answered as if
  // it had come directly.
  if (request.url.startsWith('http://')) {
    const target = new URL(request.url);
    request.url = target.pathname + target.search;
    response.setHeader('X-Via-Proxy', target.host);
  }
  response.setHeader('Content-Type', 'application/json');
  response.setHeader('X-Test', 'e2e');
  if (request.url === '/login') {
    response.setHeader('Set-Cookie', 'session=e2e-cookie; Path=/; HttpOnly');
    response.end('{}');
    return;
  }
  if (request.url === '/releases/latest') {
    response.writeHead(302, { Location: '/releases/tag/v99.0.0' });
    response.end();
    return;
  }
  if (request.url === '/releases/tag/v99.0.0') releasePageOpened = true;
  if (request.url.startsWith('/admin?as=')) {
    response.writeHead(request.url.endsWith('=admin') ? 200 : 403);
    response.end('{}');
    return;
  }
  if (request.url === '/xml') {
    response.setHeader('Content-Type', 'text/xml; charset=utf-8');
    response.end('<s:Order xmlns:s="urn:e2e"><s:price>4.20</s:price></s:Order>');
    return;
  }
  if (request.url === '/redirect') {
    response.writeHead(302, { Location: '/echo?redirected=1' });
    response.end();
    return;
  }
  if (request.url === '/spec/private.json' && request.headers.authorization !== SPEC_LOGIN) {
    response.writeHead(401, { 'www-authenticate': 'Basic realm="docs"' });
    response.end();
    return;
  }
  if (request.url === '/hub/negotiate?negotiateVersion=1') {
    response.end(
      JSON.stringify({
        connectionToken: 'e2e',
        availableTransports: [{ transport: 'WebSockets', transferFormats: ['Text'] }],
      }),
    );
    return;
  }
  if (request.url === '/spec/changing.json') {
    response.end(JSON.stringify(changingSpec));
    return;
  }
  if (request.url === '/spec/openapi.json' || request.url === '/spec/private.json') {
    // A description with a relative server, as the Swagger Petstore has.
    response.end(
      JSON.stringify({
        openapi: '3.0.4',
        info: { title: 'Pets from a URL' },
        servers: [{ url: '/api/v3' }],
        paths: {
          '/pet': {
            post: {
              summary: 'Add a pet',
              parameters: [
                { name: 'mode', in: 'query', schema: { type: 'string', enum: ['fast', 'safe'] } },
              ],
              responses: {
                200: {
                  description: 'Added',
                  content: { 'application/json': { example: { id: 7 } } },
                },
              },
            },
          },
        },
        components: {
          securitySchemes: {
            login: { type: 'oauth2', flows: { password: { tokenUrl: '/token', scopes: {} } } },
          },
        },
      }),
    );
    return;
  }
  if (request.url in largeBodies) {
    response.end(largeBodies[request.url]);
    return;
  }
  if (request.url === '/token') {
    let form = '';
    request.on('data', (chunk) => (form += chunk));
    request.on('end', () => {
      const fields = new URLSearchParams(form);
      tokenRequests.push({ authorization: request.headers.authorization ?? null, fields });
      const signedIn = fields.get('grant_type') === 'authorization_code';
      response.end(
        signedIn
          ? '{"access_token":"e2e-user-token","token_type":"Bearer"}'
          : '{"access_token":"e2e-token","token_type":"Bearer","expires_in":3600}',
      );
    });
    return;
  }
  if (request.url.startsWith('/authorize?')) {
    // The sign-in page: "signs in" at once and sends the browser back.
    const query = new URL(request.url, 'http://localhost').searchParams;
    signIns.push(query);
    const back = new URL(query.get('redirect_uri'));
    back.searchParams.set('code', 'e2e-code');
    back.searchParams.set('state', query.get('state'));
    response.writeHead(302, { Location: back.toString() });
    response.end();
    return;
  }
  if (!request.url.startsWith('/echo')) {
    response.end('{"hello":"world","price":1.10,"items":[1,2]}');
    return;
  }
  // /echo: what arrived, so the test can check headers and body were sent.
  let received = '';
  request.on('data', (chunk) => (received += chunk));
  request.on('end', () => {
    response.end(
      JSON.stringify({
        method: request.method,
        url: request.url,
        contentType: request.headers['content-type'] ?? null,
        xClient: request.headers['x-client'] ?? null,
        authorization: request.headers.authorization ?? null,
        body: received,
      }),
    );
  });
});
// /chat: a WebSocket that sends every (short) text message back.
// /hub: a SignalR hub that answers every call with its arguments.
function hubAnswer(record) {
  const { type, invocationId, arguments: result } = JSON.parse(record.replace('\x1e', ''));
  return type === 1 ? JSON.stringify({ type: 3, invocationId, result }) : '{}';
}
server.on('upgrade', (request, socket) => {
  const accept = createHash('sha1')
    .update(`${request.headers['sec-websocket-key']}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
    .digest('base64');
  socket.write(
    `HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`,
  );
  socket.on('error', () => {});
  socket.on('data', (frame) => {
    const text = 0x81;
    if (frame[0] !== text) {
      socket.end();
      return;
    }
    const mask = frame.subarray(2, 6);
    const payload = frame.subarray(6).map((byte, index) => byte ^ mask[index % 4]);
    const answer =
      request.url === '/hub?id=e2e'
        ? Buffer.from(`${hubAnswer(payload.toString())}\x1e`)
        : Buffer.concat([Buffer.from('echo: '), payload]);
    socket.write(Buffer.concat([Buffer.from([text, answer.length]), answer]));
  });
});
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));

// A gRPC server that sends every message back (HTTP/2 without TLS).
const grpcServer = http2.createServer();
grpcServer.on('stream', (stream, headers) => {
  const chunks = [];
  stream.on('data', (chunk) => chunks.push(chunk));
  stream.on('end', () => {
    const known = headers[':path'] === '/shop.Echo/Say';
    stream.respond(
      { ':status': 200, 'content-type': 'application/grpc' },
      { waitForTrailers: true },
    );
    // 12: the server has no such method.
    stream.on('wantTrailers', () => stream.sendTrailers({ 'grpc-status': known ? '0' : '12' }));
    stream.end(known ? Buffer.concat(chunks) : undefined);
  });
});
await new Promise((resolve) => grpcServer.listen(0, '127.0.0.1', resolve));
grpcServer.unref();
const origin = `http://127.0.0.1:${server.address().port}`;
const okUrl = `${origin}/json`;
const echoUrl = `${origin}/echo`;
const closedUrl = `http://127.0.0.1:${await freePort()}/`;

// --- Start the program -----------------------------------------------------

/** The program's key file for secrets (inside the temporary data folder). */
const identityFile = path.join(webviewData, 'identity.txt');
// A CI key of the user must not mix into the test.
const environment = { ...process.env };
delete environment.CDOG_IDENTITY;
const { start } = await import(DRIVERS[process.platform]);
const started = Date.now();
try {
  driver = await start({
    program,
    dataDir: webviewData,
    onOutput: (chunk) => (output += chunk),
    env: {
      ...environment,
      CDOG_IDENTITY_FILE: identityFile,
      // The request history goes there too, never into the user's.
      CDOG_DATA_DIR: webviewData,
      CDOG_CONFIG_DIR: webviewData,
      // The newest version is looked up here, never on GitHub.
      CDOG_LATEST_RELEASE: `${origin}/releases/latest`,
      // The browser for OAuth 2 sign-ins: a script that follows the redirect.
      BROWSER: `'${process.execPath}' '${path.join(ROOT, 'apps', 'desktop', 'e2e', 'fake-browser.mjs')}'`,
      RUST_BACKTRACE: '1',
    },
  });
} catch (error) {
  finish(error.message);
}
steps.push(`window opened after ${((Date.now() - started) / 1000).toFixed(1)} s`);

const { evaluate } = driver;

/** Polls `expression` until it returns something truthy. */
async function waitFor(expression, what) {
  for (let attempt = 0; attempt < 80; attempt++) {
    if (!driver.running()) finish(`program exited while waiting for ${what}`);
    const value = await evaluate(expression);
    if (value) return value;
    await sleep(250);
  }
  finish(`no ${what}`);
}

async function send(url) {
  await evaluate(`(() => {
    const input = document.querySelector('.url-bar__input');
    input.value = ${JSON.stringify(url)};
    input.dispatchEvent(new Event('input', { bubbles: true }));
    document.querySelector('.url-bar button[type=submit]').click();
  })()`);
}

const text = (selector) =>
  `document.querySelector('${selector}')?.textContent.trim().replace(/\\s+/g, ' ')`;

// Without an open request the start page asks what to send.
await waitFor(`!!document.querySelector('.start-page__input')`, 'start page');
steps.push('start page shown');
await evaluate(`(() => {
  const input = document.querySelector('.start-page__input');
  input.value = 'curl -X POST ${okUrl}';
  input.dispatchEvent(new Event('input', { bubbles: true }));
})()`);
await waitFor(`!document.querySelector('.start-page__form [type=submit]').disabled`, 'recognised');
await evaluate(`document.querySelector('.start-page__form [type=submit]').click()`);
await waitFor(
  `document.querySelector('.url-bar__input')?.value === '${okUrl}' && document.querySelector('.url-bar select').value === 'POST'`,
  'request from the pasted cURL command',
);
steps.push('cURL command pasted on the start page opened as a request');
await evaluate(`document.querySelector('.tab-bar__tab .icon-button').click()`);
await waitFor(`!!document.querySelector('.start-page__input')`, 'start page after closing');
await evaluate(`(() => {
  const input = document.querySelector('.start-page__input');
  input.value = '${okUrl}';
  input.dispatchEvent(new Event('input', { bubbles: true }));
})()`);
await waitFor(`!document.querySelector('.start-page__form [type=submit]').disabled`, 'recognised');
await evaluate(`document.querySelector('.start-page__form [type=submit]').click()`);
await waitFor(`!!document.querySelector('.url-bar__input')`, 'URL field');
steps.push('URL field shown');

// --- 35. A newer version is pointed out -----------------------------------------

await waitFor(
  `document.querySelector('.version-notice')?.textContent.includes('99.0.0')`,
  'hint about the newer version',
);
await evaluate(`document.querySelector('.version-notice .button').click()`);
for (let attempt = 0; attempt < 40 && !releasePageOpened; attempt++) await sleep(250);
check(releasePageOpened, 'the release opens in the browser');
await evaluate(`document.querySelector('.version-notice .icon-button').click()`);
await waitFor(`!document.querySelector('.version-notice')`, 'hint closed');

// --- 1. Successful request ---------------------------------------------------

await send(okUrl);
const status = await waitFor(text('.response__status'), 'response status');
check(status.startsWith('200'), `status shown: ${status}`);
const body = await evaluate(`document.querySelector('.response-body__text')?.textContent ?? ''`);
check(body.includes('"price": 1.10'), 'JSON body formatted, number kept exactly');
check(driver.running(), 'program still running after send');

// --- 2. Failing request ------------------------------------------------------

await send(closedUrl);
const failure = await waitFor(text('.response__failure'), 'failure message');
check(failure.length > 0, `failure shown: ${failure.slice(0, 60)}…`);
await sleep(500);
check(driver.running(), 'program still running after a failed send');

// --- 3. A saved request in a collection ---------------------------------------

/** Chooses an entry of the navigation rail. */
const goTo = (area) => `document.querySelector('.navigation-rail [data-area="${area}"]').click()`;

/** Clicks the tree entry whose text contains `name`; true if found. */
const clickTreeEntry = (name) => `(() => {
  const entry = [...document.querySelectorAll('.tree-node__main')]
    .find((button) => button.textContent.includes(${JSON.stringify(name)}));
  entry?.click();
  return Boolean(entry);
})()`;

// The collection's environment "Dev" points at the test server (step 5).
const devFile = path.join(collectionDir, 'environments', 'dev.toml');
writeFileSync(devFile, readFileSync(devFile, 'utf8').replace('http://localhost:8080', origin));

// A project with a collection that is not open yet (step 35).
const projectDir = path.join(path.dirname(collectionDir), 'depot-project');
const projectFile = path.join(projectDir, 'project.toml');
mkdirSync(path.join(projectDir, 'stock'), { recursive: true });
// Both files as they were written before 0.6.
writeFileSync(
  path.join(projectDir, 'stock', 'collection.toml'),
  `format = "api-client/collection"
version = 1
id = "0193a8f2-7c1e-7b40-9d3a-5f2c8e1b4b01"
name = "Stock API"
`,
);
writeFileSync(
  projectFile,
  `format = "api-client/project"
version = 1
id = "0193a8f2-7c1e-7b40-9d3a-5f2c8e1b4b02"
name = "Depot"
collections = [
    "stock",
]
`,
);

// The app reopens remembered collections on start: remember the copy, reload.
await evaluate(`(() => {
  localStorage.setItem('openCollections', ${JSON.stringify(JSON.stringify([collectionDir]))});
  localStorage.setItem('projects', ${JSON.stringify(JSON.stringify([{ root: projectDir, name: 'Depot' }]))});
  setTimeout(() => location.reload(), 0);
  return true;
})()`);
await sleep(500);
await waitFor(clickTreeEntry('Health'), 'request "Health" in the collection tree');
steps.push('collection reopened as a tree, request opened');
await waitFor(
  `document.querySelector('.request-editor__input')?.value === 'Health'`,
  'request "Health" in the editor',
);

const savedUrl = `${okUrl}?saved=1`;
await evaluate(`(() => {
  const input = document.querySelector('.url-bar__input');
  input.value = ${JSON.stringify(savedUrl)};
  input.dispatchEvent(new Event('input', { bubbles: true }));
  document.querySelector('.request-editor__header .button').click();
})()`);
const healthFile = path.join(collectionDir, 'health.toml');
let saved = '';
for (let attempt = 0; attempt < 40 && !saved.includes(savedUrl); attempt++) {
  await sleep(250);
  saved = readFileSync(healthFile, 'utf8');
}
check(saved.includes(`url = "${savedUrl}"`), 'edited URL saved to health.toml');
check(saved.includes('name = "Health"'), 'saved file keeps the request name');

await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const savedStatus = await waitFor(text('.response__status'), 'response of the saved request');
check(savedStatus.startsWith('200'), `saved request sent: ${savedStatus}`);
check(driver.running(), 'program still running after saving and sending');

check(
  await evaluate(
    `(() => { const bar = document.querySelector('.sidebar'); return bar.scrollWidth <= bar.clientWidth; })()`,
  ),
  'sidebar fits its width (no sideways scrolling)',
);

// Files repaired outside the app: when its window gets the focus again, the
// problems are gone and the open request shows what is on disk.
check(
  (await evaluate(text('.sidebar__problems')))?.includes('broken.toml'),
  'damaged files listed under the collection',
);
writeFileSync(
  path.join(collectionDir, 'products', 'broken.toml'),
  'format = "cdog/request"\nversion = 1\nid = "0198c5a0-0000-7000-8000-0000000000e2"\nname = "Repaired"\n\n[request]\nmethod = "GET"\nurl = "{{baseUrl}}/repaired"\n',
);
rmSync(path.join(collectionDir, 'products', 'wrong.toml'));
writeFileSync(healthFile, saved.replace('saved=1', 'saved=2'));
await evaluate(`window.dispatchEvent(new Event('focus'))`);
await waitFor(
  `!document.querySelector('.sidebar__problems') && document.querySelector('.sidebar').textContent.includes('Repaired')`,
  'repaired files taken over',
);
await waitFor(
  `document.querySelector('.url-bar__input')?.value.endsWith('saved=2')`,
  'open request taken over from disk',
);
steps.push('files changed outside the app taken over, problems gone');

// --- 4. Headers and body ------------------------------------------------------

/** Sets a form control's value the way typing would. */
/**
 * Opens the menu of the button at `trigger` and chooses the entries with
 * these ids one after another (submenus first).
 */
async function chooseFromMenu(trigger, ...ids) {
  await evaluate(`document.querySelector(${JSON.stringify(trigger)}).click()`);
  for (const id of ids) {
    const selector = `.menu [data-item="${id}"]`;
    await waitFor(`!!document.querySelector(${JSON.stringify(selector)})`, `menu entry ${id}`);
    await evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`);
  }
}

/** Opens the collection's page by a click on its name, as a tab of its own. */
async function openCollectionPage() {
  await evaluate(`(() => {
    window.e2eFront = document.querySelector('.tab-bar__tab--active .tab-bar__select');
    document.querySelector('.sidebar__collection-name').click();
  })()`);
  await waitFor(`!!document.querySelector('.defaults-page')`, 'page of the collection');
}

/** Saves it, closes its tab and goes back to the tab that was in front. */
async function saveCollectionPage(what) {
  const save = `document.querySelector('.defaults-page__header .button')`;
  await waitFor(`!${save}.disabled`, 'changes to save');
  await evaluate(`${save}.click()`);
  await waitFor(`!document.querySelector('.tab-bar__tab--active .tab-bar__dirty')`, what);
  await evaluate(`(() => {
    document.querySelector('.tab-bar__tab--active .icon-button').click();
    window.e2eFront?.click();
  })()`);
  await waitFor(`!document.querySelector('.defaults-page')`, 'page of the collection closed');
}

const setValue = (selector, value, event = 'input') => `(() => {
  const element = document.querySelector(${JSON.stringify(selector)});
  element.value = ${JSON.stringify(value)};
  element.dispatchEvent(new Event(${JSON.stringify(event)}, { bubbles: true }));
  return true;
})()`;

const jsonBody = '{"price": 1.10}';
await evaluate(setValue('.url-bar__select', 'POST', 'change'));
await evaluate(setValue('.url-bar__input', echoUrl));
// Headers section (after Params): add a row and fill it.
await evaluate(`document.querySelectorAll('.request-editor__section')[1].click()`);
await waitFor(`!!document.querySelector('.request-editor__panel .rows-editor')`, 'headers section');
await evaluate(`[...document.querySelectorAll('.rows-editor button')].at(-1).click()`);
await waitFor(`document.querySelectorAll('.rows-editor__input').length === 2`, 'header row');
await evaluate(setValue('.rows-editor__input', 'X-Client'));
await evaluate(`(() => {
  const value = document.querySelectorAll('.rows-editor__input')[1];
  value.value = 'e2e';
  value.dispatchEvent(new Event('input', { bubbles: true }));
})()`);
// Body section: JSON with a number that must arrive exactly as typed.
await evaluate(`document.querySelectorAll('.request-editor__section')[2].click()`);
await waitFor(`!!document.querySelector('input[name=body-kind][value=json]')`, 'body section');
await evaluate(`document.querySelector('input[name=body-kind][value=json]').click()`);
await waitFor(`!!document.querySelector('.body-editor .cm-content')`, 'body editor');
await evaluate(`(() => {
  document.querySelector('.body-editor .cm-content').focus();
  document.execCommand('selectAll');
  document.execCommand('insertText', false, ${JSON.stringify(jsonBody)});
})()`);
// Every token colour is a class of its own; plain text would have one.
await waitFor(
  `new Set([...document.querySelectorAll('.body-editor .cm-line span')].map((token) => getComputedStyle(token).color)).size >= 3`,
  'syntax colours in the request body',
);
steps.push('method, header and JSON body entered');

await evaluate(`document.querySelector('.request-editor__header .button').click()`);
saved = '';
for (let attempt = 0; attempt < 40 && !saved.includes('X-Client'); attempt++) {
  await sleep(250);
  saved = readFileSync(healthFile, 'utf8');
}
check(
  saved.includes('method = "POST"') && saved.includes('[[request.headers]]'),
  'method and header saved to health.toml',
);
check(saved.includes('type = "json"') && saved.includes('1.10'), 'JSON body saved to health.toml');

await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const echoed = await waitFor(
  `(() => {
    const body = document.querySelector('.response-body__text')?.textContent ?? '';
    return body.includes('"method": "POST"') ? body : null;
  })()`,
  'echo of the sent request',
);
check(
  await evaluate(
    `new Set([...document.querySelectorAll('.response-body .cm-line span')].map((token) => getComputedStyle(token).color)).size >= 3`,
  ),
  'syntax colours in the response body',
);
check(echoed.includes('"xClient": "e2e"'), 'header received by the server');
check(echoed.includes('"contentType": "application/json"'), 'Content-Type set for the JSON body');
check(echoed.includes('{\\"price\\": 1.10}'), 'body received exactly as entered');
check(driver.running(), 'program still running after sending headers and body');

// --- 5. Environment and variables -------------------------------------------

await evaluate(`(() => {
  const select = document.querySelector('.environment-picker__select');
  select.value = [...select.options].find((option) => option.text === 'Dev').value;
  select.dispatchEvent(new Event('change', { bubbles: true }));
})()`);
await evaluate(setValue('.url-bar__select', 'GET', 'change'));
await evaluate(setValue('.url-bar__input', '{{baseUrl}}/echo'));
const previewed = await waitFor(
  `(() => {
    const text = document.querySelector('.request-editor__preview')?.textContent ?? '';
    return text.includes(${JSON.stringify(echoUrl)}) ? text : null;
  })()`,
  'URL preview with the environment',
);
steps.push(`environment chosen, URL previewed: ${previewed.trim()}`);

await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const resolved = await waitFor(
  `(() => {
    const body = document.querySelector('.response-body__text')?.textContent ?? '';
    return body.includes('"method": "GET"') ? body : null;
  })()`,
  'echo of the request sent with the environment',
);
check(resolved.length > 0, '{{baseUrl}} resolved from the environment when sending');
check(driver.running(), 'program still running after sending with an environment');

// --- 6. Secrets -----------------------------------------------------------------

const secretValue = 'e2e-s3cr3t';
// Open the editor of the chosen environment and add a secret variable.
await evaluate(`document.querySelector('.environment-picker .icon-button').click()`);
await waitFor(`!!document.querySelector('.environment-editor')`, 'environment editor');
await evaluate(
  `[...document.querySelectorAll('.environment-editor .rows-editor .button')].at(-1).click()`,
);
await waitFor(
  `document.querySelectorAll('.environment-editor .rows-editor__secret-input').length === 3`,
  'new variable row',
);
await evaluate(`(() => {
  const inputs = [...document.querySelectorAll('.environment-editor .rows-editor__input')];
  const [name, value] = inputs.slice(-2);
  [...document.querySelectorAll('.environment-editor .rows-editor__secret-input')].at(-1).click();
  name.value = 'token';
  name.dispatchEvent(new Event('input', { bubbles: true }));
  value.value = ${JSON.stringify(secretValue)};
  value.dispatchEvent(new Event('input', { bubbles: true }));
})()`);
// The second one is red (after "no colour").
await evaluate(`document.querySelectorAll('.environment-editor__color')[1].click()`);
await evaluate(`document.querySelector('.environment-editor [type=submit]').click()`);
await waitFor(`!document.querySelector('.environment-editor')`, 'environment saved');
await waitFor(
  `!!document.querySelector('.environment-picker .environment-dot')`,
  'colour of the environment in the header',
);
check(
  readFileSync(devFile, 'utf8').includes('color = "red"'),
  'the colour is stored in the environment file',
);

const secretsFile = path.join(collectionDir, 'secrets', 'dev.age');
let encrypted = '';
for (let attempt = 0; attempt < 40 && !encrypted; attempt++) {
  await sleep(250);
  try {
    encrypted = readFileSync(secretsFile, 'utf8');
  } catch {
    // not written yet
  }
}
check(
  encrypted.startsWith('-----BEGIN AGE ENCRYPTED FILE-----') && !encrypted.includes(secretValue),
  'secret saved encrypted to secrets/dev.age',
);
const devText = readFileSync(devFile, 'utf8');
check(
  devText.includes('secret = true') && !devText.includes(secretValue),
  'dev.toml only marks it',
);
const recipients = readFileSync(path.join(collectionDir, '.age-recipients'), 'utf8');
check(/^age1/m.test(recipients), 'own public key written to .age-recipients');
check(readFileSync(identityFile, 'utf8').includes('AGE-SECRET-KEY-'), 'own key created outside');
check(
  !(await evaluate(`document.body.innerHTML.includes(${JSON.stringify(secretValue)})`)),
  'secret value not in the window',
);

await evaluate(setValue('.url-bar__input', '{{baseUrl}}/echo?token={{token}}'));
const masked = await waitFor(
  `(() => {
    const text = document.querySelector('.request-editor__preview')?.textContent ?? '';
    return text.includes('token=••••••') ? text : null;
  })()`,
  'masked secret in the URL preview',
);
check(!masked.includes(secretValue), 'secret masked in the preview');
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const withSecret = await waitFor(
  `(() => {
    const body = document.querySelector('.response-body__text')?.textContent ?? '';
    return body.includes('token=') ? body : null;
  })()`,
  'echo of the request with the secret',
);
check(withSecret.includes(`token=${secretValue}`), 'secret decrypted and sent');
check(driver.running(), 'program still running after sending a secret');

// --- 7. Recipients ----------------------------------------------------------------

/** A throwaway public key (its private key was never kept). */
const teamKey =
  'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOcrctpxeDVU0DQbIWlXheSUkd5TRgpltLt6mDZYjBzg test';
await evaluate(`[...document.querySelectorAll('.environment-picker .icon-button')].at(-1).click()`);
const ownKey = await waitFor(
  `document.querySelector('.recipients-dialog .link-button') &&
    (document.querySelector('.recipients-dialog__input--own')?.value || null)`,
  'recipients dialog with the own key',
);
check(recipients.includes(ownKey), 'dialog shows the own key from .age-recipients');

// A protected SSH key of the user: pasted, its passphrase asked for once.
const KEY_FIXTURES = path.join(ROOT, 'crates/cdog_secrets/src/tests/fixtures');
const sshPublic = readFileSync(path.join(KEY_FIXTURES, 'locked.pub'), 'utf8')
  .split(' ')
  .slice(0, 2)
  .join(' ');
await evaluate(`[...document.querySelectorAll('.recipients-dialog .link-button')].at(-1).click()`);
await waitFor(`document.querySelectorAll('.keys-dialog__item').length >= 1`, 'own keys listed');
await evaluate(
  setValue('.keys-dialog textarea', readFileSync(path.join(KEY_FIXTURES, 'locked'), 'utf8')),
);
await evaluate(`document.querySelector('.keys-dialog [type=submit]').click()`);
await waitFor(`!!document.querySelector('.keys-dialog [type=password]')`, 'passphrase asked for');
await evaluate(setValue('.keys-dialog [type=password]', 'open sesame'));
await evaluate(`document.querySelector('.keys-dialog [type=submit]').click()`);
await waitFor(
  `[...document.querySelectorAll('.keys-dialog__key')].some((key) => key.textContent === ${JSON.stringify(sshPublic)})`,
  'SSH key added',
);
check(
  readdirSync(path.join(path.dirname(identityFile), 'keys')).length === 2,
  'SSH key stored with its encrypted passphrase',
);
await evaluate(`document.querySelector('.keys-dialog__actions--end button').click()`);
await waitFor(`!document.querySelector('.keys-dialog')`, 'keys dialog closed');
await evaluate(`(() => {
  const input = [...document.querySelectorAll('.recipients-dialog__input')].at(-1);
  input.value = ${JSON.stringify(teamKey)};
  input.dispatchEvent(new Event('input', { bubbles: true }));
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
})()`);
await waitFor(
  `document.querySelectorAll('.recipients-dialog__item').length === 2`,
  'team key in the list',
);
await evaluate(`document.querySelector('.recipients-dialog [type=submit]').click()`);
await waitFor(`!document.querySelector('.recipients-dialog')`, 'recipients saved');
const recipientsAfter = readFileSync(path.join(collectionDir, '.age-recipients'), 'utf8');
check(
  recipientsAfter.includes(ownKey) && recipientsAfter.includes(teamKey),
  'team key added to .age-recipients',
);
const reencrypted = readFileSync(secretsFile, 'utf8');
check(
  reencrypted !== encrypted && reencrypted.startsWith('-----BEGIN AGE ENCRYPTED FILE-----'),
  'secrets re-encrypted for the new list',
);

await evaluate(setValue('.url-bar__input', '{{baseUrl}}/echo?again=1&token={{token}}'));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const afterChange = await waitFor(
  `(() => {
    const body = document.querySelector('.response-body__text')?.textContent ?? '';
    return body.includes('again=1') ? body : null;
  })()`,
  'echo after re-encrypting',
);
check(afterChange.includes(`token=${secretValue}`), 'secret still decrypts after re-encrypting');
check(driver.running(), 'program still running after changing recipients');

// --- 8. Variable precedence -----------------------------------------------------

/** Waits for an echo whose URL contains `part` and returns the body. */
const echoWith = (part, what) =>
  waitFor(
    `(() => {
      const body = document.querySelector('.response-body__text')?.textContent ?? '';
      return body.includes(${JSON.stringify(part)}) ? body : null;
    })()`,
    what,
  );

// Collection variable `path`, on the page of the collection.
await openCollectionPage();
await evaluate(`document.querySelector('.defaults-page .rows-editor .button').click()`);
await waitFor(
  `document.querySelectorAll('.defaults-page .rows-editor__input').length === 2`,
  'collection variable row',
);
await evaluate(`(() => {
  const [name, value] = document.querySelectorAll('.defaults-page .rows-editor__input');
  name.value = 'path';
  name.dispatchEvent(new Event('input', { bubbles: true }));
  value.value = 'from-collection';
  value.dispatchEvent(new Event('input', { bubbles: true }));
})()`);
await saveCollectionPage('collection variables saved');
const collectionText = readFileSync(path.join(collectionDir, 'collection.toml'), 'utf8');
check(
  collectionText.includes('[[variables]]') && collectionText.includes('from-collection'),
  'collection variable saved to collection.toml',
);

await evaluate(setValue('.url-bar__input', '{{baseUrl}}/echo?scope={{path}}'));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
await echoWith('scope=from-collection', 'echo with the collection variable');
steps.push('collection variable used when sending');

// A request variable of the same name is stronger.
await evaluate(`document.querySelectorAll('.request-editor__section')[4].click()`);
await waitFor(`!!document.querySelector('.request-editor__panel .rows-editor')`, 'variables tab');
await evaluate(`document.querySelector('.request-editor__panel .rows-editor .button').click()`);
await waitFor(
  `document.querySelectorAll('.request-editor__panel .rows-editor__input').length === 2`,
  'request variable row',
);
await evaluate(`(() => {
  const [name, value] = document.querySelectorAll('.request-editor__panel .rows-editor__input');
  name.value = 'path';
  name.dispatchEvent(new Event('input', { bubbles: true }));
  value.value = 'from-request';
  value.dispatchEvent(new Event('input', { bubbles: true }));
})()`);
await waitFor(
  `(document.querySelector('.request-editor__preview')?.textContent ?? '').includes('scope=from-request')`,
  'preview with the request variable',
);
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
await echoWith('scope=from-request', 'echo with the request variable');
steps.push('request variable overrides the collection variable');

await evaluate(`document.querySelector('.request-editor__header .button').click()`);
saved = '';
for (let attempt = 0; attempt < 40 && !saved.includes('from-request'); attempt++) {
  await sleep(250);
  saved = readFileSync(healthFile, 'utf8');
}
check(saved.includes('[[request.variables]]'), 'request variable saved to health.toml');
check(driver.running(), 'program still running after sending with layered variables');

// --- 9. Authentication ----------------------------------------------------------

// Bearer auth on the collection, the token being the secret of step 6.
await openCollectionPage();
await evaluate(`document.querySelectorAll('.defaults-page__section')[1].click()`);
await waitFor(`!!document.querySelector('.defaults-page .auth-editor__select')`, 'auth section');
await evaluate(setValue('.defaults-page .auth-editor__select', 'bearer', 'change'));
await waitFor(`!!document.querySelector('.defaults-page .auth-editor__input')`, 'token field');
await evaluate(setValue('.defaults-page .auth-editor__input', '{{token}}'));
await saveCollectionPage('collection auth saved');
const withAuth = readFileSync(path.join(collectionDir, 'collection.toml'), 'utf8');
check(
  withAuth.includes('type = "bearer"') &&
    withAuth.includes('{{token}}') &&
    !withAuth.includes(secretValue),
  'collection auth saved with the variable, not the secret',
);

await evaluate(setValue('.url-bar__input', '{{baseUrl}}/echo?auth=1'));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const authorized = await echoWith('auth=1', 'echo with inherited auth');
check(
  authorized.includes(`"authorization": "Bearer ${secretValue}"`),
  'request inherits bearer auth with the decrypted secret',
);
check(driver.running(), 'program still running after sending with auth');

// OAuth 2 client credentials on the collection: the token is fetched once.
await openCollectionPage();
await evaluate(`document.querySelectorAll('.defaults-page__section')[1].click()`);
await waitFor(`!!document.querySelector('.defaults-page .auth-editor__select')`, 'auth section');
await evaluate(setValue('.defaults-page .auth-editor__select', 'oauth2', 'change'));
await waitFor(
  `document.querySelectorAll('.defaults-page .auth-editor__input').length === 4`,
  'OAuth 2 fields',
);
await evaluate(`(() => {
  const inputs = document.querySelectorAll('.defaults-page .auth-editor__input');
  ['{{baseUrl}}/token', 'e2e-client', '{{token}}', 'read'].forEach((value, index) => {
    inputs[index].value = value;
    inputs[index].dispatchEvent(new Event('input', { bubbles: true }));
  });
  return true;
})()`);
await saveCollectionPage('collection OAuth 2 saved');
const withOAuth = readFileSync(path.join(collectionDir, 'collection.toml'), 'utf8');
check(
  withOAuth.includes('type = "oauth2"') &&
    withOAuth.includes('client_secret = "{{token}}"') &&
    !withOAuth.includes(secretValue) &&
    !withOAuth.includes('e2e-token'),
  'OAuth 2 saved with the variable, never the secret or the token',
);
for (const round of [1, 2]) {
  await evaluate(setValue('.url-bar__input', `{{baseUrl}}/echo?oauth=${round}`));
  await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
  const echoed = await echoWith(`oauth=${round}`, `echo with OAuth 2 (${round})`);
  check(
    echoed.includes('"authorization": "Bearer e2e-token"'),
    `OAuth 2 token sent as bearer (${round})`,
  );
}
check(
  tokenRequests.length === 1 && tokenRequests[0]?.authorization?.startsWith('Basic '),
  `token fetched once with client authentication (${tokenRequests.length})`,
);
check(driver.running(), 'program still running after sending with OAuth 2');

// The authorization code: the browser signs in once, with PKCE.
await openCollectionPage();
await evaluate(`document.querySelectorAll('.defaults-page__section')[1].click()`);
await waitFor(
  `document.querySelectorAll('.defaults-page .auth-editor__select').length === 2`,
  'OAuth 2 grant',
);
await evaluate(`(() => {
  const grant = document.querySelectorAll('.defaults-page .auth-editor__select')[1];
  grant.value = 'authorizationCode';
  grant.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await waitFor(
  `document.querySelectorAll('.defaults-page .auth-editor__input').length === 6`,
  'sign-in fields',
);
await evaluate(`(() => {
  const inputs = document.querySelectorAll('.defaults-page .auth-editor__input');
  // Authorization URL, and no client secret: a public client.
  for (const [index, value] of [[1, '{{baseUrl}}/authorize'], [4, '']]) {
    inputs[index].value = value;
    inputs[index].dispatchEvent(new Event('input', { bubbles: true }));
  }
  return true;
})()`);
await saveCollectionPage('collection sign-in saved');
const withSignIn = readFileSync(path.join(collectionDir, 'collection.toml'), 'utf8');
check(
  withSignIn.includes('grant = "authorization-code"') && !withSignIn.includes('e2e-user-token'),
  'authorization code saved, never the token',
);
for (const round of [1, 2]) {
  await evaluate(setValue('.url-bar__input', `{{baseUrl}}/echo?pkce=${round}`));
  await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
  const echoed = await echoWith(`pkce=${round}`, `echo after signing in (${round})`);
  check(
    echoed.includes('"authorization": "Bearer e2e-user-token"'),
    `signed-in token sent as bearer (${round})`,
  );
}
const exchange = tokenRequests.at(-1)?.fields;
check(
  signIns.length === 1 &&
    signIns[0].get('code_challenge_method') === 'S256' &&
    exchange?.get('code') === 'e2e-code' &&
    exchange?.get('client_id') === 'e2e-client' &&
    (exchange?.get('code_verifier') ?? '').length === 43,
  `signed in once with PKCE (${signIns.length} sign-ins)`,
);
check(driver.running(), 'program still running after signing in');

// --- 10. Multipart and binary bodies ---------------------------------------------

const fileContent = 'hello from e2e';
mkdirSync(path.join(collectionDir, 'files'), { recursive: true });
writeFileSync(path.join(collectionDir, 'files', 'hello.txt'), fileContent);

await evaluate(`document.querySelectorAll('.request-editor__section')[2].click()`);
await waitFor(`!!document.querySelector('input[name=body-kind][value=multipart]')`, 'body kinds');
await evaluate(`document.querySelector('input[name=body-kind][value=multipart]').click()`);
await waitFor(`!!document.querySelector('.multipart-editor')`, 'multipart editor');
await evaluate(`document.querySelector('.multipart-editor .button').click()`);
await waitFor(
  `document.querySelectorAll('.multipart-editor__input').length === 2`,
  'multipart field',
);
await evaluate(`(() => {
  const [name, value] = document.querySelectorAll('.multipart-editor__input');
  name.value = 'upload';
  name.dispatchEvent(new Event('input', { bubbles: true }));
  document.querySelectorAll('.multipart-editor input[type=checkbox]')[1].click();
  value.value = 'files/hello.txt';
  value.dispatchEvent(new Event('input', { bubbles: true }));
})()`);
await evaluate(setValue('.url-bar__input', '{{baseUrl}}/echo?multi=1'));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const uploaded = await echoWith('multi=1', 'echo of the multipart upload');
check(
  uploaded.includes('multipart/form-data') &&
    uploaded.includes('filename=\\"hello.txt\\"') &&
    uploaded.includes(fileContent),
  'multipart upload sends the file from the collection folder',
);

await evaluate(`document.querySelector('input[name=body-kind][value=binary]').click()`);
await waitFor(`!!document.querySelector('.body-editor__file-input')`, 'binary body field');
await evaluate(setValue('.body-editor__file-input', 'files/hello.txt'));
await evaluate(setValue('.url-bar__input', '{{baseUrl}}/echo?bin=1'));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const binary = await echoWith('bin=1', 'echo of the binary body');
check(
  binary.includes('"contentType": "application/octet-stream"') &&
    binary.includes(`"body": "${fileContent}"`),
  'binary body sends the file as it is',
);
check(driver.running(), 'program still running after sending files');

// --- 11. Certificate check --------------------------------------------------------

await evaluate(`document.querySelectorAll('.request-editor__section')[5].click()`);
await waitFor(`!!document.querySelector('.certificate-check-field__select')`, 'settings tab');
check(
  !(await evaluate(`!!document.querySelector('.request-editor__insecure')`)),
  'no warning while certificates are checked',
);
await evaluate(setValue('.certificate-check-field__select', 'off', 'change'));
await waitFor(
  `!!document.querySelector('.request-editor__insecure')`,
  'warning about the switched-off check',
);
steps.push('switching the certificate check off shows a warning');
await evaluate(`document.querySelector('.request-editor__header .button').click()`);
saved = '';
for (let attempt = 0; attempt < 40 && !saved.includes('verify_tls'); attempt++) {
  await sleep(250);
  saved = readFileSync(healthFile, 'utf8');
}
check(saved.includes('verify_tls = false'), 'switched-off check saved to health.toml');
await evaluate(setValue('.url-bar__input', '{{baseUrl}}/echo?unchecked=1'));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
await echoWith('unchecked=1', 'echo without certificate check');
check(driver.running(), 'program still running after sending without certificate check');

// --- 12. cURL ---------------------------------------------------------------------

const pasted = `curl '${echoUrl}?curl=1' -H 'X-Client: pasted' --data-raw '{"a":1}' --compressed`;
// Toolbar: Open, New, Paste cURL, Import Postman.
await chooseFromMenu('.sidebar__toolbar .menu-button', 'import', 'import-curl');
await waitFor(`!!document.querySelector('.curl-import__text')`, 'cURL import dialog');
await evaluate(setValue('.curl-import__text', pasted));
await evaluate(`document.querySelector('.curl-import [type=submit]').click()`);
await waitFor(`!document.querySelector('.curl-import')`, 'pasted command opened');
const notice = await evaluate(
  `[...document.querySelectorAll('.request-editor__note')].map((note) => note.textContent).join(' ')`,
);
check(notice.includes('--compressed'), 'ignored cURL options are pointed out');
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const fromCurl = await echoWith('curl=1', 'echo of the pasted cURL command');
check(
  fromCurl.includes('"method": "POST"') && fromCurl.includes('"xClient": "pasted"'),
  'pasted cURL command sent with its method and header',
);

// Captured messages of a Blazor app: a ping and a click.
const click = Buffer.from('960180c0', 'hex');
const packed = (text) => Buffer.concat([Buffer.from([0xd9, text.length]), Buffer.from(text)]);
const clickBody = Buffer.concat([
  click,
  packed('BeginInvokeDotNetFromJS'),
  Buffer.from([0x95, 0xa1, 0x31, 0xc0]),
  packed('DispatchEventAsync'),
  Buffer.from([0x01]),
  packed('[{"eventHandlerId":3,"eventName":"click"},{}]'),
  Buffer.from([0x90]),
]);
const captured = Buffer.concat([
  Buffer.from([0x02, 0x91, 0x06, clickBody.length]),
  clickBody,
]).toString('base64');
await chooseFromMenu('.sidebar__toolbar .menu-button', 'read-signalr');
await waitFor(`!!document.querySelector('.signalr__text')`, 'dialog for SignalR messages');
await evaluate(setValue('.signalr__text', captured));
await evaluate(`document.querySelector('.signalr [type=submit]').click()`);
await waitFor(`document.querySelectorAll('.signalr__message').length === 2`, 'two messages');
await evaluate(`document.querySelectorAll('.signalr__message')[1].click()`);
await waitFor(
  `document.querySelector('.signalr__content')?.textContent.includes('"eventHandlerId": 3')`,
  'the click of the Blazor message',
);
await evaluate(`document.querySelector('.signalr__actions .button').click()`);
await waitFor(`!document.querySelector('.signalr')`, 'dialog closed');
steps.push('captured SignalR and Blazor messages are read');

await evaluate(`(() => {
  window.__copied = null;
  Object.defineProperty(navigator, 'clipboard', {
    value: { writeText: async (text) => { window.__copied = text; } },
    configurable: true,
  });
  document.querySelector('.request-editor__tools .button').click();
})()`);
const copiedCurl = await waitFor(`window.__copied`, 'copied cURL command');
check(
  copiedCurl.startsWith('curl') &&
    copiedCurl.includes(`'${echoUrl}?curl=1'`) &&
    copiedCurl.includes("--header 'X-Client: pasted'"),
  'request copied as a cURL command',
);
check(driver.running(), 'program still running after the cURL round trip');

// --- 13. Postman import -----------------------------------------------------------

const postmanFile = path.join(
  ROOT,
  'crates/cdog_interchange/src/tests/fixtures/shop.postman_collection.json',
);
const importedDir = path.join(collections, 'imported-from-postman');
const importAck = await evaluate(`window.__TAURI_INTERNALS__.invoke('execute', {
  command: {
    type: 'importCollection',
    file: ${JSON.stringify(postmanFile)},
    path: ${JSON.stringify(importedDir)},
  },
})`);
check(
  importAck?.type === 'collectionImported' &&
    importAck.collection.name === 'Shop API' &&
    importAck.skipped.length === 1,
  'Postman export imported, left-out parts reported',
);
const importedSettings = readFileSync(path.join(importedDir, 'collection.toml'), 'utf8');
check(
  importedSettings.includes('name = "Shop API"') && importedSettings.includes('type = "bearer"'),
  'imported collection written with its auth',
);
const login = readFileSync(path.join(importedDir, 'auth', 'login.toml'), 'utf8');
check(login.includes('url = "{{baseUrl}}/auth/login"'), 'imported request written to its folder');
check(
  login.includes('[request.scripts]') && login.includes('pm.environment.set'),
  'imported Postman test script taken over',
);
const openapiFile = path.join(ROOT, 'crates/cdog_interchange/src/tests/fixtures/shop.openapi.yaml');
const fromOpenapi = path.join(collections, 'imported-from-openapi');
const openapiAck = await evaluate(`window.__TAURI_INTERNALS__.invoke('execute', {
  command: {
    type: 'importCollection',
    file: ${JSON.stringify(openapiFile)},
    path: ${JSON.stringify(fromOpenapi)},
  },
})`);
check(
  openapiAck?.type === 'collectionImported' && openapiAck.skipped.length === 2,
  'OpenAPI description imported, left-out parts reported',
);
const openapiSettings = readFileSync(path.join(fromOpenapi, 'collection.toml'), 'utf8');
check(
  openapiSettings.includes('value = "https://eu.api.example.com/v1"'),
  'OpenAPI server written as baseUrl',
);
const openapiEnvironments = path.join(fromOpenapi, 'environments');
check(
  openapiAck.collection.environments.map((environment) => environment.name).join() ===
    'Production,Staging' &&
    readdirSync(openapiEnvironments)
      .map((file) => readFileSync(path.join(openapiEnvironments, file), 'utf8'))
      .some((text) => text.includes('value = "https://staging.example.com/v1"')),
  'every OpenAPI server is an environment',
);
check(
  readdirSync(fromOpenapi, { recursive: true })
    .filter((file) => file.endsWith('.toml'))
    .map((file) => readFileSync(path.join(fromOpenapi, file), 'utf8'))
    .some((text) => text.includes('Name already taken')),
  'OpenAPI responses are described in the docs',
);
const swaggerFile = path.join(ROOT, 'crates/cdog_interchange/src/tests/fixtures/pets.swagger.yaml');
const fromSwagger = path.join(collections, 'imported-from-swagger');
const swaggerAck = await evaluate(`window.__TAURI_INTERNALS__.invoke('execute', {
  command: {
    type: 'importCollection',
    file: ${JSON.stringify(swaggerFile)},
    path: ${JSON.stringify(fromSwagger)},
  },
})`);
check(
  swaggerAck?.type === 'collectionImported' &&
    swaggerAck.skipped.length === 0 &&
    readFileSync(path.join(fromSwagger, 'collection.toml'), 'utf8').includes(
      'value = "https://pets.example.com/v2"',
    ),
  'Swagger 2.0 description imported',
);
const splitFile = path.join(
  ROOT,
  'crates/cdog_interchange/src/tests/fixtures/split-api/openapi.yaml',
);
const fromSplit = path.join(collections, 'imported-from-split');
const splitAck = await evaluate(`window.__TAURI_INTERNALS__.invoke('execute', {
  command: {
    type: 'importCollection',
    file: ${JSON.stringify(splitFile)},
    path: ${JSON.stringify(fromSplit)},
  },
})`);
const splitRequest = readdirSync(fromSplit, { recursive: true })
  .filter((file) => file.endsWith('.toml'))
  .map((file) => readFileSync(path.join(fromSplit, file), 'utf8'))
  .find((text) => text.includes('Order something'));
check(
  splitAck?.type === 'collectionImported' &&
    splitAck.skipped.length === 0 &&
    splitRequest?.includes('bone') &&
    splitRequest.includes('X-Subscription'),
  'OpenAPI description spread over several files imported with its second login',
);
const wsdlFile = path.join(ROOT, 'crates/cdog_interchange/src/tests/fixtures/wsdl/tea-shop.wsdl');
const fromWsdl = path.join(collections, 'imported-from-wsdl');
const wsdlAck = await evaluate(`window.__TAURI_INTERNALS__.invoke('execute', {
  command: {
    type: 'importCollection',
    file: ${JSON.stringify(wsdlFile)},
    path: ${JSON.stringify(fromWsdl)},
  },
})`);
const soapRequest = readdirSync(fromWsdl, { recursive: true })
  .filter((file) => file.endsWith('.toml'))
  .map((file) => readFileSync(path.join(fromWsdl, file), 'utf8'))
  .find((text) => text.includes('name = "PlaceOrder"'));
check(
  wsdlAck?.type === 'collectionImported' &&
    wsdlAck.skipped.length === 1 &&
    soapRequest?.includes('<ns:tea>green</ns:tea>') &&
    soapRequest.includes('urn:tea:PlaceOrder'),
  'WSDL description imported with its schemas as SOAP requests',
);
const brunoFile = path.join(
  ROOT,
  'crates/cdog_interchange/src/tests/fixtures/bruno-shop/bruno.json',
);
const fromBruno = path.join(collections, 'imported-from-bruno');
const brunoAck = await evaluate(`window.__TAURI_INTERNALS__.invoke('execute', {
  command: {
    type: 'importCollection',
    file: ${JSON.stringify(brunoFile)},
    path: ${JSON.stringify(fromBruno)},
  },
})`);
check(
  brunoAck?.type === 'collectionImported' &&
    brunoAck.collection.name === 'Shop (Bruno)' &&
    brunoAck.collection.environments.length === 1,
  'Bruno collection imported with its environment',
);
const brunoEnvironment = readFileSync(path.join(fromBruno, 'environments', 'local.toml'), 'utf8');
check(
  brunoEnvironment.includes('baseUrl') && brunoEnvironment.includes('secret = true'),
  'Bruno environment written, secrets marked',
);
// Without a target folder an import stays unsaved until "save as".
const unsavedAck = await evaluate(`window.__TAURI_INTERNALS__.invoke('execute', {
  command: { type: 'importCollection', file: ${JSON.stringify(openapiFile)}, path: null },
})`);
const unsavedRoot = unsavedAck?.collection?.root ?? '';
check(
  unsavedAck?.collection?.temporary === true && unsavedRoot.includes('cdog-unsaved'),
  'import without a folder stays unsaved in a temporary folder',
);
const savedAs = path.join(collections, 'saved-from-unsaved');
const savedAck = await evaluate(`window.__TAURI_INTERNALS__.invoke('execute', {
  command: {
    type: 'saveCollectionAs',
    collectionId: ${JSON.stringify(unsavedAck?.collection?.id ?? '')},
    path: ${JSON.stringify(savedAs)},
  },
})`);
check(
  savedAck?.collection?.temporary === false &&
    readFileSync(path.join(savedAs, 'collection.toml'), 'utf8').includes('Shop API') &&
    !existsSync(unsavedRoot),
  'save as moves the collection to the chosen folder',
);
// From a URL: downloaded through the HTTP adapter, relative server resolved.
const fromUrl = await evaluate(`window.__TAURI_INTERNALS__.invoke('import_url', {
  url: ${JSON.stringify(`${origin}/spec/openapi.json`)},
})`);
check(
  fromUrl?.collection?.name === 'Pets from a URL' &&
    fromUrl.collection.temporary === true &&
    fromUrl.collection.variables?.[0]?.value === `${origin}/api/v3`,
  `import from a URL resolves the relative server (${fromUrl?.collection?.variables?.[0]?.value})`,
);
// What the description says about auth, values and responses comes along.
const petFile = (name) => readFileSync(path.join(fromUrl.collection.root, name), 'utf8');
check(
  petFile('collection.toml').includes('grant = "password"') &&
    petFile('collection.toml').includes(`token_url = "${origin}/token"`),
  'OAuth 2 of the description is set on the collection',
);
check(
  petFile('add-a-pet.toml').includes('`fast`, `safe`') &&
    petFile('add-a-pet.examples.toml').includes('"id": 7'),
  'allowed values are documented, the response is kept as an example',
);
// The same behind HTTP Basic: the app asks for the login and tries again.
const collectionCount = `document.querySelector('.sidebar').textContent.split('Pets from a URL').length`;
const importedBefore = await evaluate(collectionCount);
await chooseFromMenu('.sidebar__toolbar .menu-button', 'import', 'import-url');
await waitFor(`!!document.querySelector('.dialog-host__input')`, 'question for the URL');
await evaluate(setValue('.dialog-host__input', `${origin}/spec/private.json`));
await evaluate(`document.querySelector('.dialog-host [type=submit]').click()`);
await waitFor(`!!document.querySelector('.dialog-host [type=password]')`, 'question for the login');
await evaluate(setValue('.dialog-host [type=text]', 'reader'));
await evaluate(setValue('.dialog-host [type=password]', 'e2e-only'));
await evaluate(`document.querySelector('.dialog-host [type=checkbox]').click()`);
await evaluate(`document.querySelector('.dialog-host [type=submit]').click()`);
await waitFor(
  `!document.querySelector('.dialog-host') && ${collectionCount} > ${importedBefore}`,
  'collection imported with a login',
);
steps.push('description behind HTTP Basic imported after asking for the login');
// A remembered login is encrypted in the collection and used for updates;
// secrets of the collection itself are in the same file.
const invoke = (command, args) =>
  evaluate(`window.__TAURI_INTERNALS__.invoke('${command}', ${JSON.stringify(args)})`);
const privateSpec = `${origin}/spec/private.json`;
const remembering = await invoke('import_url', {
  url: privateSpec,
  login: { username: 'reader', password: 'e2e-only', remember: true },
});
const rememberingId = remembering.collection.id;
const updateAck = await invoke('check_update_from_url', {
  collectionId: rememberingId,
  url: privateSpec,
  login: null,
});
check(updateAck?.type === 'updateChecked', 'the update uses the remembered login');
const inherited = { redirects: 'inherit', timeoutSeconds: null, cookies: 'inherit' };
const noScripts = { preRequest: '', postResponse: '' };
await invoke('execute', {
  command: {
    type: 'saveDefaults',
    collectionId: rememberingId,
    itemId: rememberingId,
    variables: [{ name: 'shared', value: 'e2e-shared', enabled: true, secret: true }],
    auth: { kind: 'none' },
    certificateCheck: 'inherit',
    scripts: noScripts,
    docs: '',
    transport: inherited,
  },
});
const curlOf = await invoke('query', {
  query: {
    type: 'curl',
    method: 'GET',
    url: `${origin}/{{shared}}`,
    headers: [],
    pathParams: [],
    body: { kind: 'none' },
    variables: [],
    auth: { kind: 'inherit' },
    certificateCheck: 'inherit',
    transport: inherited,
    scripts: noScripts,
    context: { collectionId: rememberingId, requestId: null, environmentId: null },
  },
});
check(curlOf?.command?.includes('/e2e-shared'), 'a secret of the collection is used');
const rememberingRoot = remembering.collection.root;
const collectionSecrets = readFileSync(
  path.join(rememberingRoot, 'secrets', '.collection.age'),
  'utf8',
);
check(
  collectionSecrets.startsWith('-----BEGIN AGE ENCRYPTED FILE-----') &&
    !['collection.toml', '.source.toml'].some((name) =>
      /e2e-(only|shared)/.test(readFileSync(path.join(rememberingRoot, name), 'utf8')),
    ),
  'login and secret of the collection are only stored encrypted',
);
await invoke('execute', { command: { type: 'closeCollection', collectionId: rememberingId } });
const loginInUrl = await evaluate(`window.__TAURI_INTERNALS__.invoke('import_url', {
  url: ${JSON.stringify(`${origin.replace('://', '://reader:e2e-only@')}/spec/private.json`)},
})`);
check(
  loginInUrl?.collection?.variables?.[0]?.value === `${origin}/api/v3`,
  'login in the address is used, but not written into the collection',
);
// Updating, all in the window: nothing is written before the user says so,
// what they changed stays unless they decide otherwise.
const specUrl = `${origin}/spec/changing.json`;
const unsavedFolder = path.dirname(unsavedRoot);
const unsavedBefore = new Set(readdirSync(unsavedFolder));
const inSidebar = (name) =>
  `[...document.querySelectorAll('.sidebar__collection')].find((entry) => entry.textContent.includes(${JSON.stringify(name)}))`;
await chooseFromMenu('.sidebar__toolbar .menu-button', 'import', 'import-url');
await waitFor(`!!document.querySelector('.dialog-host__input')`, 'question for the URL');
await evaluate(setValue('.dialog-host__input', specUrl));
await evaluate(`document.querySelector('.dialog-host [type=submit]').click()`);
await waitFor(`!!${inSidebar('Changing API')}`, 'collection to update imported');
const changingRoot = path.join(
  unsavedFolder,
  readdirSync(unsavedFolder).find((name) => !unsavedBefore.has(name)),
);
const compareWithSource = async (shown, what) => {
  await evaluate(`${inSidebar('Changing API')}.querySelector('.menu-button').click()`);
  for (const id of ['update', 'update-url']) {
    await waitFor(`!!document.querySelector('.menu [data-item="${id}"]')`, `menu entry ${id}`);
    await evaluate(`document.querySelector('.menu [data-item="${id}"]').click()`);
  }
  await waitFor(`!!document.querySelector('.dialog-host__input')`, 'suggested address');
  await evaluate(`document.querySelector('.dialog-host [type=submit]').click()`);
  return waitFor(shown, what);
};
await compareWithSource(
  `!document.querySelector('.dialog-host__input') && !!document.querySelector('.dialog-host')`,
  'an unchanged source has nothing to update',
);
await evaluate(`document.querySelector('.dialog-host .button--primary').click()`);
const orderFile = path.join(changingRoot, 'create-order.toml');
const orderBefore = readFileSync(orderFile, 'utf8').replace('Creates it.', 'My notes.');
writeFileSync(
  orderFile,
  `${orderBefore}\n[request.auth]\ntype = "bearer"\ntoken = "{{mine}}"\n\n[request.scripts]\npost_response = "log('mine')"\n`,
);
changingSpec = {
  ...changingSpec,
  paths: {
    '/orders': {
      post: {
        ...changingSpec.paths['/orders'].post,
        description: 'Creates an order.',
        requestBody: { content: { 'application/json': { example: { item: 2 } } } },
      },
    },
    '/health': {
      get: {
        summary: 'Health check',
        responses: {
          200: {
            content: {
              'application/json': {
                schema: {
                  type: 'object',
                  required: ['id'],
                  properties: { hello: { type: 'string' }, price: { type: 'string' } },
                },
              },
            },
          },
        },
      },
    },
  },
};
const updateShown = await compareWithSource(text('.update-area__changes'), 'preview of the update');
check(
  ['My notes.', 'Creates an order.', 'Health check', 'Get order'].every((part) =>
    updateShown.includes(part),
  ),
  'the preview shows both versions, new and missing requests',
);
check(
  !readFileSync(orderFile, 'utf8').includes('"item": 2') &&
    !existsSync(path.join(changingRoot, 'health-check.toml')),
  'nothing is written before the user says so',
);
await evaluate(`document.querySelectorAll('.update-area__choice input')[1].click()`);
await evaluate(`document.querySelector('.update-area__header .button--primary').click()`);
await waitFor(`!document.querySelector('.update-area')`, 'update taken over');
const orderAfter = readFileSync(orderFile, 'utf8');
check(
  orderAfter.includes('"item": 2') &&
    orderAfter.includes('Creates an order.') &&
    orderAfter.includes('{{mine}}') &&
    orderAfter.includes("log('mine')") &&
    existsSync(path.join(changingRoot, 'health-check.toml')),
  'update takes over the body and the chosen docs, keeps auth and scripts',
);
// Responses are compared with the description, here one that came with the update.
await waitFor(clickTreeEntry('Health check'), 'updated request in the collection tree');
await waitFor(`document.querySelector('.url-bar__input')?.value.endsWith('/health')`, 'its tab');
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const schemaTab = `[...document.querySelectorAll('.response__tab')]
  .find((tab) => tab.textContent.trim().startsWith('Schema'))`;
await waitFor(`!!${schemaTab}`, 'tab for the comparison with the description');
await evaluate(`${schemaTab}.click()`);
const schemaShown = await waitFor(text('.schema-findings'), 'comparison with the description');
check(
  ['$.id', '$.price', '$.items'].every((place) => schemaShown.includes(place)) &&
    !schemaShown.includes('$.hello'),
  `the response is compared with the description (${schemaShown})`,
);
// The next steps go on with the tab from before, and its body.
await evaluate(`[...document.querySelectorAll('.response__tab')]
  .find((tab) => tab.textContent.includes('Body')).click()`);
await evaluate(`document.querySelector('.tab-bar__tab--active .icon-button').click()`);
check(driver.running(), 'program still running after importing');

// --- 14. Large responses -----------------------------------------------------------

// Measured in the window: from the click until the body is in the page and
// painted, and the longest gap between two frames meanwhile (a frozen
// window shows as a long gap).
const measure = (expectedStart, minimum) => `new Promise((resolve) => {
  const start = performance.now();
  let last = start;
  let maxGap = 0;
  let shown = null;
  const tick = (now) => {
    maxGap = Math.max(maxGap, now - last);
    last = now;
    if (shown === null) requestAnimationFrame(tick);
    else resolve({ shownMs: Math.round(shown), maxGapMs: Math.round(maxGap) });
  };
  requestAnimationFrame(tick);
  // Formatted bodies are in the code viewer, which draws only the visible
  // lines (its full length is on the element); others are plain text.
  const done = () => {
    const viewer = document.querySelector('.response-body__text .code-viewer');
    const shownText = viewer
      ? (viewer.querySelector('.cm-content')?.textContent ?? '')
      : (document.querySelector('pre.response-body__text')?.textContent ?? '');
    const length = viewer ? Number(viewer.dataset.length) : shownText.length;
    return shownText.startsWith(${JSON.stringify(expectedStart)}) && length >= ${minimum};
  };
  new MutationObserver((_, observer) => {
    if (!done()) return;
    observer.disconnect();
    requestAnimationFrame(() => (shown = performance.now() - start));
  }).observe(document.body, { childList: true, subtree: true, characterData: true });
  document.querySelector('.url-bar button[type=submit]').click();
})`;
for (const [size, minimum, formatted] of [
  ['0.9', 900_000, true],
  ['10', 1_000_000, false],
]) {
  await evaluate(setValue('.url-bar__select', 'GET', 'change'));
  await evaluate(setValue('.url-bar__input', `${origin}/large/${size}`));
  // Lines of the code viewer join without line breaks: "[" then "  {".
  const { shownMs, maxGapMs } = await evaluate(measure(formatted ? '[  {' : '[{', minimum));
  const truncated = await evaluate(
    `[...document.querySelectorAll('.response-body__note')].some((note) => note.textContent.includes('MB'))`,
  );
  check(
    shownMs < 5000 && maxGapMs < 2000 && truncated !== formatted,
    `${size} MB JSON response shown ${formatted ? 'formatted' : 'truncated'} in ${shownMs} ms (longest frame gap ${maxGapMs} ms)`,
  );
}
await evaluate(`document.querySelectorAll('.response__tab')[1].click()`);
await waitFor(`!!document.querySelector('.response__headers')`, 'headers after a large response');
check(driver.running(), 'program still running after large responses');

// --- 15. Scripts -------------------------------------------------------------------

/**
 * Replaces the text of the `index`-th script editor (CodeMirror) the way
 * typing would: focus, select all, insert.
 */
const setScript = (index, text) => `(() => {
  const content = document.querySelectorAll('.scripts-editor .cm-content')[${index}];
  content.focus();
  document.execCommand('selectAll');
  document.execCommand('insertText', false, ${JSON.stringify(text)});
  return true;
})()`;

// Step 14 left the headers of the response open.
await evaluate(
  `[...document.querySelectorAll('.response__tab')].find((tab) => tab.textContent.includes('Body')).click()`,
);
await evaluate(`document.querySelectorAll('.request-editor__section')[6].click()`);
await waitFor(
  `document.querySelectorAll('.scripts-editor .cm-content').length === 2`,
  'script editors',
);

// A syntax error is marked at once, while the TypeScript service starts…
await evaluate(setScript(0, 'const = ;'));
await waitFor(`!!document.querySelector('.scripts-editor .cm-lintRange-error')`, 'syntax mark');
check(true, 'syntax error marked while the checker starts');
await evaluate(setScript(0, 'req.method;'));
await waitFor(`!document.querySelector('.scripts-editor .cm-lintRange-error')`, 'mark removed');
// … then the checker marks a wrong member once it has started…
await evaluate(setScript(0, 'req.methd;'));
await waitFor(`!!document.querySelector('.scripts-editor .cm-lintRange-error')`, 'checker mark');
check(true, 'checker marks an unknown member of req');
// … and completion offers the API.
await evaluate(setScript(0, 'req.'));
const offered = await waitFor(
  `document.querySelector('.cm-tooltip-autocomplete')?.textContent ?? null`,
  'completion list',
);
check(
  offered.includes('setHeader') && offered.includes('method'),
  'completion offers the members of req',
);

await evaluate(
  setScript(
    0,
    "const client: string = 'from-script';\nreq.setHeader('X-Client', client);\nenv.set('fromPre', 'v1');\nlog('pre ran');",
  ),
);
await evaluate(
  setScript(
    1,
    "const echoed = res.json<{ xClient: string; method: string }>();\nlog('status ' + res.status + ' ' + echoed.xClient);\nenv.set('echoed', echoed.method);\ntest('status is 200', () => expect(res.status).toBe(200));\ntest('fails on purpose', () => expect(echoed).toHaveProperty('missing'));",
  ),
);
await evaluate(setValue('.url-bar__select', 'GET', 'change'));
await evaluate(setValue('.url-bar__input', `${echoUrl}?script={{fromPre}}`));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const scripted = await echoWith('script=v1', 'echo after the pre-request script');
check(
  scripted.includes('"xClient": "from-script"'),
  'pre-request script set a header and a variable used in the URL',
);
await waitFor(
  `[...document.querySelectorAll('.response__tab')].some((tab) => tab.textContent.includes('Log'))`,
  'log tab',
);
await evaluate(
  `[...document.querySelectorAll('.response__tab')].find((tab) => tab.textContent.includes('Log')).click()`,
);
const logText = await waitFor(
  `document.querySelector('.response__logs')?.textContent ?? null`,
  'script log',
);
check(
  logText.includes('pre ran') && logText.includes('status 200 from-script'),
  `both scripts logged (${JSON.stringify(logText)})`,
);
const testsTab = await evaluate(
  `[...document.querySelectorAll('.response__tab')].find((tab) => tab.textContent.includes('Tests'))?.textContent ?? ''`,
);
await evaluate(
  `[...document.querySelectorAll('.response__tab')].find((tab) => tab.textContent.includes('Tests')).click()`,
);
const testList = await waitFor(
  `document.querySelector('.test-results')?.textContent ?? null`,
  'test results',
);
check(
  testsTab.includes('1/2') &&
    testList.includes('status is 200') &&
    testList.includes('expected') &&
    testList.includes('to have property missing'),
  `tests listed with the failure (${JSON.stringify(testsTab)})`,
);
await evaluate(setValue('.url-bar__input', `${echoUrl}?second={{echoed}}`));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
await waitFor(
  `[...document.querySelectorAll('.response__tab')].some((tab) => tab.textContent.includes('Body'))`,
  'response tabs',
);
await evaluate(
  `[...document.querySelectorAll('.response__tab')].find((tab) => tab.textContent.includes('Body')).click()`,
);
await echoWith('second=GET', 'echo with the variable from the post-response script');
check(true, 'post-response script set a variable for the next request');

// A broken script stops the request and says where.
await evaluate(setScript(0, 'log(1);\nconst = ;'));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const scriptFailure = await waitFor(
  `document.querySelector('.response__failure')?.textContent ?? null`,
  'script failure',
);
check(
  scriptFailure.includes('line 2'),
  `syntax error of the pre-request script reported (${JSON.stringify(scriptFailure)})`,
);
// So does an error while running, with the line as written.
await evaluate(setScript(0, 'type A = { x: number };\n\nconst a: any = undefined;\na.x;'));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const runtimeFailure = await waitFor(
  `(() => {
    const text = document.querySelector('.response__failure')?.textContent ?? '';
    return text.includes('TypeError') ? text : null;
  })()`,
  'runtime failure',
);
check(
  runtimeFailure.includes('line 4'),
  `runtime error of the pre-request script names its line (${JSON.stringify(runtimeFailure)})`,
);
check(driver.running(), 'program still running after scripts');

// --- 16. Keyboard shortcuts -----------------------------------------------------------

// Real key presses, not synthetic DOM events.
const { pressCtrl } = driver;

// Ctrl+Enter in the script editor sends instead of adding a line.
await evaluate(setValue('.url-bar__input', `${echoUrl}?keys=1`));
await evaluate(setScript(0, 'log(1);'));
await pressCtrl('Enter', 'Enter');
await echoWith('keys=1', 'echo sent with Ctrl+Enter');
const scriptAfter = await evaluate(
  `document.querySelectorAll('.scripts-editor .cm-content')[0].textContent`,
);
check(
  scriptAfter === 'log(1);',
  `Ctrl+Enter sent from the script editor without a new line (${JSON.stringify(scriptAfter)})`,
);
// The environment picker belongs to requests of a collection.
await waitFor(clickTreeEntry('Health'), 'request "Health" in the collection tree');
await waitFor(`!!document.querySelector('.environment-picker__select')`, 'environment picker');
await pressCtrl('e', 'KeyE');
check(
  await evaluate(`document.activeElement?.classList.contains('environment-picker__select')`),
  'Ctrl+E focuses the environment picker',
);

// --- 17. Collection scripts ---------------------------------------------------------

// A pre-request script of the collection, set on its page,
// runs before the request's own and is saved to collection.toml.
await openCollectionPage();
await evaluate(`document.querySelectorAll('.defaults-page__section')[2].click()`);
await waitFor(
  `document.querySelectorAll('.defaults-page .cm-content').length === 2`,
  'collection script editors',
);
await evaluate(`(() => {
  const content = document.querySelectorAll('.defaults-page .cm-content')[0];
  content.focus();
  document.execCommand('selectAll');
  document.execCommand('insertText', false, "req.setHeader('X-Client', 'from-collection');");
})()`);
await saveCollectionPage('collection scripts saved');
const collectionToml = readFileSync(path.join(collectionDir, 'collection.toml'), 'utf8');
check(
  collectionToml.includes('[scripts]') && collectionToml.includes('from-collection'),
  'collection script saved to collection.toml',
);
await evaluate(setValue('.url-bar__input', `${echoUrl}?collection=1`));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const fromCollection = await echoWith('collection=1', 'echo with the collection script');
check(
  fromCollection.includes('"xClient": "from-collection"'),
  'collection pre-request script ran before sending',
);

// --- 18. Request history --------------------------------------------------------------

// Every sent request is in the history, the secret of step 6 never.
const historyFile = path.join(webviewData, 'history.jsonl');
const historyLength = () =>
  readFileSync(historyFile, 'utf8')
    .split('\n')
    .filter((line) => line.trim()).length;
const historyText = readFileSync(historyFile, 'utf8');
check(
  historyText.includes('/echo') && historyText.includes('"version":1'),
  'sent requests recorded in the history file',
);
check(!historyText.includes(secretValue), 'secret masked in the history file');
await evaluate(goTo('history'));
const historyCount = await waitFor(
  `document.querySelectorAll('.history-list__entry').length || null`,
  'history entries',
);
check(historyCount > 10, `history lists the sent requests (${historyCount})`);
await evaluate(`document.querySelector('.history-list__entry').click()`);
await waitFor(text('.response__status'), 'response of the history entry');
check(true, 'a history entry opens as a new tab with its response');
// Long contents scroll inside their panel; the window itself never grows.
check(
  await evaluate(`document.documentElement.scrollHeight <= window.innerHeight`),
  'the navigation stays in the window next to a response',
);
await evaluate(goTo('requests'));

// --- 19. Params --------------------------------------------------------------------

// A path variable gets its value in the params table; a query parameter
// switched off there leaves the URL and is not sent.
await evaluate(setValue('.url-bar__input', `${echoUrl}/:id?keep=1&drop=2`));
await evaluate(`document.querySelectorAll('.request-editor__section')[0].click()`);
await waitFor(`!!document.querySelector('.params-editor__input')`, 'path variable field');
await evaluate(setValue('.params-editor__input', '42'));
await evaluate(
  `document.querySelectorAll('.params-editor .rows-editor input[type=checkbox]')[1].click()`,
);
const withoutDrop = await waitFor(
  `(() => { const url = document.querySelector('.url-bar__input').value; return url.includes('drop') ? null : url; })()`,
  'query parameter switched off',
);
check(withoutDrop.endsWith('/:id?keep=1'), `switched-off parameter left the URL (${withoutDrop})`);
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
await echoWith('/echo/42?keep=1', 'echo with the path variable filled in');
check(true, 'path variable replaced when sending');

// --- 20. Duplicate and move -------------------------------------------------------

/** Opens the menu of the tree entry `name` in the collection "Shop API" and picks `ids`. */
async function chooseFromItemMenu(name, ...ids) {
  await evaluate(`(() => {
    const section = document.querySelector('.sidebar__collection[aria-label="Shop API"]');
    const row = [...section.querySelectorAll('.tree-node__row')].find(
      (candidate) => candidate.querySelector('.tree-node__name')?.textContent === ${JSON.stringify(name)},
    );
    row.querySelector('.tree-node__actions button').click();
  })()`);
  for (const id of ids) {
    const selector = `.menu [data-item="${id}"]`;
    await waitFor(`!!document.querySelector(${JSON.stringify(selector)})`, `menu entry ${id}`);
    await evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`);
  }
}

/** The request file in `dir` whose name starts with `prefix`, if any. */
const requestFileNamed = (dir, prefix) =>
  readdirSync(dir)
    .filter((file) => file.endsWith('.toml'))
    .find((file) => readFileSync(path.join(dir, file), 'utf8').includes(`name = "${prefix}`));

await chooseFromItemMenu('Health', 'duplicate');
const copyFile = await waitFor(
  `(() => [...document.querySelectorAll('.sidebar__collection[aria-label="Shop API"] .tree-node__name')].map((name) => name.textContent).find((name) => name.startsWith('Health (')) ?? null)()`,
  'copy in the tree',
);
const copyOnDisk = requestFileNamed(collectionDir, copyFile);
check(Boolean(copyOnDisk), `duplicate written to its own file (${copyOnDisk})`);
check(
  readFileSync(path.join(collectionDir, copyOnDisk), 'utf8') !==
    readFileSync(path.join(collectionDir, 'health.toml'), 'utf8'),
  'duplicate has its own id',
);

// Into the folder "Products" through the dialog (the keyboard way).
await chooseFromItemMenu(copyFile, 'move', 'move-to');
await waitFor(`!!document.querySelector('.dialog-host select')`, 'destination list');
await evaluate(`(() => {
  const select = document.querySelector('.dialog-host select');
  select.value = [...select.options].find((option) => option.text.endsWith('/ Products')).value;
  select.dispatchEvent(new Event('change', { bubbles: true }));
  document.querySelector('.dialog-host [type=submit]').click();
})()`);
const productsDir = path.join(collectionDir, 'products');
let movedFile;
for (let attempt = 0; attempt < 40 && !movedFile; attempt++) {
  await sleep(250);
  movedFile = requestFileNamed(productsDir, copyFile);
}
check(Boolean(movedFile), `duplicate moved into the folder (${movedFile})`);
check(
  readFileSync(path.join(productsDir, 'folder.toml'), 'utf8').includes(`"${movedFile}"`),
  'folder order lists the moved request',
);

// --- 21. Open tabs are remembered ---------------------------------------------

// The open tabs land in the web view's storage for the next start (restoring
// them is covered by the unit tests; the program is not restarted here).
const remembered = await waitFor(
  `(() => {
    const session = JSON.parse(localStorage.getItem('openTabs') ?? 'null');
    return session && session.tabs.length >= 2 ? JSON.stringify(session) : null;
  })()`,
  'remembered tabs',
);
const session = JSON.parse(remembered);
check(
  session.version === 1 && session.tabs.some((tab) => tab.saved !== null),
  `open tabs remembered (${session.tabs.length})`,
);
check(!remembered.includes(secretValue), 'no secret in the remembered tabs');

// --- 22. Quick search --------------------------------------------------------------

// Ctrl+K, a word, Enter: the request opens.
await pressCtrl('k', 'KeyK');
await waitFor(`!!document.querySelector('.palette__input')`, 'quick search');
await evaluate(setValue('.palette__input', 'health'));
await waitFor(`document.querySelectorAll('.palette__hit').length > 0`, 'search hits');
await evaluate(
  `document.querySelector('.palette__dialog').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))`,
);
const openedName = await waitFor(
  `(() => { const name = document.querySelector('.request-editor__input'); return name && !document.querySelector('.palette') ? name.value : null; })()`,
  'request opened from the search',
);
check(openedName === 'Health', `quick search opened the request (${openedName})`);

// --- 23. Variable suggestions -----------------------------------------------------

// Typing {{ in the URL of a collection request suggests its variables.
await waitFor(clickTreeEntry('Health'), 'request "Health" in the collection tree');
await waitFor(`!!document.querySelector('.environment-picker__select')`, 'collection request');
await evaluate(setValue('.url-bar__input', '{{'));
const suggested = await waitFor(
  `document.querySelector('.variable-field__list')?.textContent ?? null`,
  'variable suggestions',
);
check(suggested.includes('baseUrl'), `variables suggested after {{ (${suggested.slice(0, 60)}…)`);

// --- 24. Redirects ---------------------------------------------------------------

// Followed by default; with "do not follow" in the request settings the 302
// itself is shown.
// In a new tab of its own: opening "Health" in the previous step finishes
// asynchronously and must not switch tabs under this step.
await sleep(1000);
await pressCtrl('n', 'KeyN');
await waitFor(`document.querySelector('.url-bar__input')?.value === ''`, 'new tab');
await evaluate(setValue('.url-bar__input', `${origin}/redirect`));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
await echoWith('redirected=1', 'redirect followed');
check(true, 'redirect followed by default');
await evaluate(`document.querySelectorAll('.request-editor__section')[5].click()`);
await waitFor(`!!document.querySelector('.transport-fields__control')`, 'transport settings');
await evaluate(setValue('select.transport-fields__control', 'stop', 'change'));
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
const redirectStatus = await waitFor(
  `(() => { const status = document.querySelector('.response__status')?.textContent ?? ''; return status.includes('302') ? status : null; })()`,
  'redirect response',
);
check(
  redirectStatus.includes('302'),
  `redirect not followed when switched off (${redirectStatus.trim()})`,
);

// --- 25. App settings: proxy -------------------------------------------------------

// A manual proxy in the settings dialog: a request for a host that does not
// exist goes through the test server acting as proxy; the settings file is
// written to the (test) configuration folder.
await evaluate(goTo('settings'));
await waitFor(`!!document.querySelector('.settings-dialog')`, 'settings dialog');
check(
  await evaluate(
    `/CDog \\d+\\.\\d+\\.\\d+/.test(document.querySelector('.about-section').textContent)`,
  ),
  'the settings show the version',
);
// The colours change at once; the accent tells the palettes and themes apart.
const accents = await evaluate(`(() => {
  const choose = (value) => {
    const select = [...document.querySelectorAll('.settings-dialog select')].find((element) => [...element.options].some((option) => option.value === value));
    select.value = value;
    select.dispatchEvent(new Event('change', { bubbles: true }));
    return getComputedStyle(document.documentElement).getPropertyValue('--color-accent').trim();
  };
  const seen = [choose('dark'), choose('light'), choose('classic')];
  choose('cdog');
  choose('system');
  return seen;
})()`);
check(new Set(accents).size === 3, `theme and colours can be chosen (${accents.join(', ')})`);
await evaluate(`(() => {
  const select = [...document.querySelectorAll('.settings-dialog select')].find((element) => [...element.options].some((option) => option.value === 'manual'));
  select.value = 'manual';
  select.dispatchEvent(new Event('change', { bubbles: true }));
})()`);
await waitFor(
  `document.querySelectorAll('.settings-dialog input[type=text]').length === 2`,
  'proxy fields',
);
await evaluate(`(() => {
  const url = document.querySelectorAll('.settings-dialog input[type=text]')[0];
  url.value = ${JSON.stringify(origin)};
  url.dispatchEvent(new Event('input', { bubbles: true }));
  // An HTTP proxy cannot pass on gRPC without TLS (step 32).
  const direct = document.querySelectorAll('.settings-dialog input[type=text]')[1];
  direct.value = '127.0.0.1';
  direct.dispatchEvent(new Event('input', { bubbles: true }));
  document.querySelector('.settings-dialog [type=submit]').click();
})()`);
await waitFor(`!document.querySelector('.settings-dialog')`, 'settings saved');
const settingsText = readFileSync(path.join(webviewData, 'settings.toml'), 'utf8');
check(
  settingsText.includes('mode = "manual"') && settingsText.includes(origin),
  'proxy saved to settings.toml',
);
await evaluate(setValue('.url-bar__input', 'http://api.example.invalid/echo?proxied=1'));
await evaluate(`document.querySelectorAll('.request-editor__section')[0].click()`);
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
await echoWith('proxied=1', 'request through the proxy');
check(true, 'request went through the configured proxy');

// --- 26. Collection runner ------------------------------------------------------

// The folder "Products" runs twice from its menu; every request of each
// iteration shows up in the table, and a result opens as a tab with its
// response.
await chooseFromItemMenu('Products', 'run');
await waitFor(`!!document.querySelector('.run-area')`, 'runs');
await evaluate(setValue('.run-area input.run-area__input', '2'));
await evaluate(`document.querySelector('.run-area [type=submit]').click()`);
const RUN_ROWS = `[...document.querySelectorAll('.run-table tbody tr')].map((row) => ({
  name: row.querySelector('.run-table__path').textContent,
  results: row.querySelectorAll('.run-table__result').length,
}))`;
const runDone = (rows) =>
  `(() => {
    const rows = ${rows};
    return document.querySelector('.run-area [type=submit]') && rows.length > 0 ? rows : null;
  })()`;
const runRows = await waitFor(runDone(RUN_ROWS), 'run results');
check(
  runRows.some(({ name }) => name.endsWith(` / ${copyFile}`)) &&
    runRows.every(({ results }) => results === 2),
  `runner ran the folder twice (${runRows.map(({ name }) => name).join(', ')})`,
);
// One result alone, in its place.
await evaluate(`document.querySelectorAll('.run-table__result')[1].click()`);
await waitFor(`!!document.querySelector('.run-details')`, 'details of the result');
const summary = () => evaluate(`document.querySelector('.run-area__status').textContent.trim()`);
const summaryBefore = await summary();
const historyBefore = historyLength();
await evaluate(`document.querySelector('.run-details .button').click()`);
for (let attempt = 0; attempt < 50 && historyLength() === historyBefore; attempt += 1) {
  await new Promise((resolve) => setTimeout(resolve, 100));
}
check(historyLength() === historyBefore + 1, 'repeating sent exactly one request');
await waitFor(runDone(RUN_ROWS), 'repeated result');
check((await summary()) === summaryBefore, 'a single result was repeated in its place');
await evaluate(`document.querySelectorAll('.run-details .button')[1].click()`);
await waitFor(
  `!document.querySelector('.run-area') && !!document.querySelector('.response-body__text')`,
  'run result opened as a tab',
);
check(true, 'run result opened with its response');

// --- 27. Export as Playwright tests ---------------------------------------------

// Through the real IPC command (native save dialogs cannot be driven from
// here), with the environment chosen in the window: its secret is read from
// the process environment, never written, and named in a .env.example.
const playwrightDir = path.join(collections, 'playwright');
mkdirSync(playwrightDir);
const specFile = path.join(playwrightDir, 'shop.spec.ts');
const exportedFlow = path.join(collectionDir, 'flows', 'exported.flow.ts');
mkdirSync(path.dirname(exportedFlow), { recursive: true });
writeFileSync(exportedFlow, "test('from a flow', async () => { await send('Health'); });\n");
const exportAck = await evaluate(`(async () => {
  const opened = await window.__TAURI_INTERNALS__.invoke('execute', {
    command: { type: 'openCollection', path: ${JSON.stringify(collectionDir)} },
  });
  const collectionId = opened.collection.id;
  const chosen = JSON.parse(localStorage.getItem('activeEnvironments') ?? '{}');
  return window.__TAURI_INTERNALS__.invoke('execute', {
    command: {
      type: 'exportCollection',
      collectionId,
      format: 'playwright',
      file: ${JSON.stringify(specFile)},
      environmentId: chosen[collectionId] ?? null,
    },
  });
})()`);
const spec = readFileSync(specFile, 'utf8');
check(
  exportAck?.type === 'collectionExported' &&
    spec.includes('test.describe("Shop API"') &&
    spec.includes("from '@playwright/test'") &&
    spec.includes('process.env.TOKEN') &&
    !spec.includes(secretValue),
  'Playwright tests written, the secret read from TOKEN',
);
check(
  spec.includes('test.describe("exported"') &&
    spec.includes("test('from a flow'") &&
    spec.includes('requests["Health"] ??='),
  'flows are part of the Playwright tests',
);
rmSync(exportedFlow);
check(
  readFileSync(path.join(playwrightDir, '.env.example'), 'utf8').includes('TOKEN='),
  '.env.example names the secret',
);

// --- 28. Flows ------------------------------------------------------------------

// A flow is created from the collection's menu, edited, saved and run against
// the real server; its tests show up with the requests they sent.
await evaluate(
  `document.querySelector('.sidebar__collection[aria-label="Shop API"] .sidebar__collection-header .menu-button').click()`,
);
await waitFor(`!!document.querySelector('.menu [data-item="flows"]')`, 'menu entry flows');
await evaluate(`document.querySelector('.menu [data-item="flows"]').click()`);
await waitFor(`!!document.querySelector('.flow-area__list')`, 'flows');
await evaluate(`document.querySelector('.flow-area__list > .button').click()`);
await waitFor(`!!document.querySelector('.dialog-host input')`, 'name of the flow');
await evaluate(setValue('.dialog-host input', 'Smoke flow'));
await evaluate(`document.querySelector('.dialog-host [type=submit]').click()`);
await waitFor(`!!document.querySelector('.flow-area .cm-content')`, 'flow editor');
const flowFile = path.join(collectionDir, 'flows', 'smoke-flow.flow.ts');
check(
  readFileSync(flowFile, 'utf8').includes('await send('),
  'new flow written with an example that sends a request',
);
// Suggestions: requests in `send`, and what TypeScript and the API know.
const typeInFlow = (text) => `(() => {
  document.querySelector('.flow-area .cm-content').focus();
  document.execCommand('selectAll');
  document.execCommand('insertText', false, ${JSON.stringify(text)});
})()`;
const flowSuggestions = (expected) =>
  waitFor(
    `(() => {
      const list = document.querySelector('.cm-tooltip-autocomplete');
      if (!list?.textContent.includes(${JSON.stringify(expected)})) return false;
      const { top, bottom, left } = list.getBoundingClientRect();
      const shown = document.elementFromPoint(left + 5, (top + bottom) / 2);
      return list.contains(shown);
    })()`,
    `suggestion ${expected}`,
  );
await evaluate(typeInFlow("send('Prod"));
await flowSuggestions('Products/');
check(true, 'flow editor suggests the requests of the collection');
check(
  await evaluate(`(() => {
    const background = (selector) =>
      getComputedStyle(document.querySelector('.flow-area ' + selector)).backgroundColor;
    return background('.cm-tooltip') === background('.cm-gutters');
  })()`),
  'suggestions have the colours of the theme',
);
await evaluate(typeInFlow('expect(1).toBe'));
await flowSuggestions('toBeGreaterThan');
await evaluate(typeInFlow('"a,b".spl'));
await flowSuggestions('split');
await evaluate(typeInFlow('exp'));
await flowSuggestions('expect');
await evaluate(typeInFlow('awa'));
await flowSuggestions('await');
check(true, 'flow editor suggests the API and TypeScript');
// The tree stays next to the editor; its plus adds a request to the flow.
await evaluate(typeInFlow("test('x', async () => {"));
await evaluate(
  `[...document.querySelectorAll('.tree-node__row')].find((row) => row.textContent.includes(${JSON.stringify(copyFile)})).querySelector('.icon-button').click()`,
);
check(
  await evaluate(
    `document.querySelector('.flow-area .cm-content').textContent.includes(${JSON.stringify(`await send("Products/${copyFile}");`)})`,
  ),
  'a request from the tree was inserted into the flow',
);
writeFileSync(path.join(collectionDir, 'flows', 'users.csv'), 'name\nAda\nBob\n');
const flowSource = `test.each(dataFile('users.csv'))('greets $name', { retries: 1 }, (user) => {
  expect(user.name).toHaveLength(3);
});
test('echoes', async () => {
  const res = await step('sends', () => send(${JSON.stringify(`Products/${copyFile}`)}));
  expect(res.status).toBe(200);
});
test('fails', async () => {
  log('from the flow');
  expect(1).toBe(2);
});
`;
await evaluate(`(() => {
  document.querySelector('.flow-area .cm-content').focus();
  document.execCommand('selectAll');
  document.execCommand('insertText', false, ${JSON.stringify(flowSource)});
})()`);
await evaluate(`document.querySelector('.flow-area__header .button--primary').click()`);
const flowResults = await waitFor(
  `(() => {
    const done = !!document.querySelector('.flow-area__header .button--primary');
    const results = document.querySelector('.flow-results')?.textContent;
    return done && results ? results : null;
  })()`,
  'flow results',
);
check(
  flowResults.includes(`Products/${copyFile} – `) && flowResults.includes('200'),
  'flow sent a request of the collection',
);
check(
  flowResults.includes('expected 1 to be 2 (line 10)') && flowResults.includes('from the flow'),
  'failed flow test shown with its line and log',
);
check(
  flowResults.includes('greets Ada') && flowResults.includes('greets Bob'),
  'one test per row of a data file',
);
check(readFileSync(flowFile, 'utf8').includes('from the flow'), 'flow saved before it ran');
check(
  flowResults.includes('✓ sends') && flowResults.includes('✓ expected 200 to be 200'),
  'timeline shows steps and checks',
);
// A request in the timeline opens with the response it got.
await evaluate(`document.querySelector('.flow-timeline__open').click()`);
await waitFor(`!document.querySelector('.flow-area')`, 'request area');
await waitFor(
  `document.querySelector('.tab-bar [aria-selected="true"]')?.textContent.includes(${JSON.stringify(copyFile)}) && document.querySelector('.response')?.textContent.includes('200')`,
  'response of the flow',
);
check(true, 'request of the timeline opened with its response');

// --- 29. Cookies ----------------------------------------------------------------

// A login outside a collection: its session cookie shows in the cookie
// manager and is on disk for the next start, but not in plain text.
await chooseFromMenu('.sidebar__toolbar .menu-button', 'new-request');
await waitFor(`document.querySelector('.url-bar__input')?.value === ''`, 'new tab');
await send(`${origin}/login`);
await waitFor(text('.response__status'), 'login response');
await evaluate(
  `[...document.querySelectorAll('.request-editor__section')].find((tab) => tab.textContent.includes('Settings') || tab.textContent.includes('Einstellungen')).click()`,
);
await evaluate(`document.querySelector('.request-editor__panel .button').click()`);
const cookieRow = await waitFor(text('.cookies-dialog__table tbody'), 'cookie manager');
check(
  cookieRow.includes('session') && cookieRow.includes('e2e-cookie'),
  'cookie of a request without a collection shown',
);
const cookieFile = path.join(webviewData, 'cookies', 'no-collection.age');
check(
  existsSync(cookieFile) && !readFileSync(cookieFile, 'utf8').includes('e2e-cookie'),
  'cookie kept encrypted for the next start',
);
await evaluate(`document.querySelector('.cookies-dialog__actions .button--primary').click()`);

// --- 30. GraphQL ----------------------------------------------------------------

// Query and variables arrive as the JSON object a GraphQL server expects.
await chooseFromMenu('.sidebar__toolbar .menu-button', 'new-request');
await waitFor(`document.querySelector('.url-bar__input')?.value === ''`, 'new tab');
await evaluate(`document.querySelectorAll('.request-editor__section')[2].click()`);
await waitFor(`!!document.querySelector('input[name=body-kind][value=graphql]')`, 'body section');
await evaluate(`document.querySelector('input[name=body-kind][value=graphql]').click()`);
await waitFor(
  `document.querySelectorAll('.graphql-editor .cm-content').length === 2`,
  'GraphQL editor',
);
const graphqlTexts = ['query Tea($id: ID!) { tea(id: $id) { name } }', '{"id": 7}'];
for (const [index, content] of graphqlTexts.entries()) {
  await evaluate(`(() => {
    document.querySelectorAll('.graphql-editor .cm-content')[${index}].focus();
    document.execCommand('selectAll');
    document.execCommand('insertText', false, ${JSON.stringify(content)});
  })()`);
}
await send(`${echoUrl}?graphql=1`);
const graphqlShown = await echoWith('graphql=1', 'echo of the GraphQL request');
// The code viewer's line numbers come first.
const graphqlEcho = JSON.parse(graphqlShown.slice(graphqlShown.indexOf('{')));
check(graphqlEcho.contentType === 'application/json', 'GraphQL sent as JSON');
const graphqlSent = JSON.parse(graphqlEcho.body);
check(
  graphqlSent.query === graphqlTexts[0] && graphqlSent.variables.id === 7,
  'GraphQL query and variables received',
);

// --- 31. WebSocket --------------------------------------------------------------

// A ws:// URL connects instead of sending; the message is written below the log.
await chooseFromMenu('.sidebar__toolbar .menu-button', 'new-request');
await waitFor(`document.querySelector('.url-bar__input')?.value === ''`, 'new tab');
await evaluate(setValue('.url-bar__input', `${origin.replace('http', 'ws')}/chat`));
await waitFor(`!!document.querySelector('.socket')`, 'WebSocket panel');
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
await waitFor(`!!document.querySelector('.socket__status--open')`, 'open WebSocket');
await waitFor(
  `/\\d\\d:\\d\\d/.test(document.querySelector('.socket__status').textContent)`,
  'time since the WebSocket is open',
);
await evaluate(`(() => {
  document.querySelector('.socket__message .cm-content').focus();
  document.execCommand('insertText', false, 'hello socket');
})()`);
await evaluate(`document.querySelector('.socket__actions .button--primary').click()`);
await waitFor(
  `document.querySelector('.socket__log')?.textContent.includes('echo: hello socket')`,
  'answer over the WebSocket',
);
steps.push('WebSocket connected, message sent and answered');
await evaluate(`document.querySelector('.url-bar__row > .button').click()`);
await waitFor(`!!document.querySelector('.socket__status--closed')`, 'closed WebSocket');
check(driver.running(), 'program still running after closing the WebSocket');

// The same tab with a SignalR hub: asked first, then called by method name.
await evaluate(setValue('.url-bar__input', `${origin.replace('http', 'signalr')}/hub`));
await waitFor(
  `document.querySelector('.socket__hint')?.textContent.includes('"target"')`,
  'hint how to call a hub',
);
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
await waitFor(`!!document.querySelector('.socket__status--open')`, 'connection to the hub');
await evaluate(`(() => {
  document.querySelector('.socket__message .cm-content').focus();
  document.execCommand('selectAll');
  document.execCommand('insertText', false, '{"target": "Add", "arguments": [20, 22]}');
})()`);
await evaluate(`document.querySelector('.socket__actions .button--primary').click()`);
await waitFor(
  `document.querySelector('.socket__log')?.textContent.includes('"invocationId":"1","result":[20,22]')`,
  'answer of the SignalR hub',
);
steps.push('SignalR hub connected, method called and answered');
await evaluate(`document.querySelector('.url-bar__row > .button').click()`);
await waitFor(
  `!!document.querySelector('.socket__status--closed')`,
  'closed connection to the hub',
);

// --- 32. gRPC -------------------------------------------------------------------

// The schema comes from the collection's protos folder; JSON in and out.
mkdirSync(path.join(collectionDir, 'protos'));
writeFileSync(
  path.join(collectionDir, 'protos', 'echo.proto'),
  `syntax = "proto3";
package shop;
service Echo { rpc Say(Text) returns (Text); }
message Text { string text = 1; int32 times = 2; }
`,
);
await waitFor(clickTreeEntry('List products'), 'request "List products" in the collection tree');
await waitFor(
  `document.querySelector('.request-editor__input')?.value === 'List products'`,
  'request "List products" in the editor',
);
await evaluate(`document.querySelectorAll('.request-editor__section')[2].click()`);
await waitFor(`!!document.querySelector('input[name=body-kind][value=json]')`, 'body section');
await evaluate(`document.querySelector('input[name=body-kind][value=json]').click()`);
await waitFor(`!!document.querySelector('.body-editor .cm-content')`, 'body editor');
await evaluate(`(() => {
  document.querySelector('.body-editor .cm-content').focus();
  document.execCommand('selectAll');
  document.execCommand('insertText', false, '{"text": "hello grpc", "times": 3}');
})()`);
// Only the server: the method is chosen from the list, which must not touch the body.
const grpcUrl = `grpc://127.0.0.1:${grpcServer.address().port}`;
await evaluate(setValue('.url-bar__input', grpcUrl));
await waitFor(`!!document.querySelector('.url-bar__method--hidden')`, 'gRPC URL recognised');
await evaluate(
  `[...document.querySelectorAll('.url-bar button')].find((b) => b.type === 'button').click()`,
);
await waitFor(
  `document.querySelector('.grpc-methods__method')?.textContent.includes('shop.Echo')`,
  'gRPC method in the list',
);
await evaluate(`document.querySelector('.grpc-methods__method').click()`);
await waitFor(
  `document.querySelector('.url-bar__input').value === '${grpcUrl}/shop.Echo/Say'`,
  'chosen gRPC method in the URL',
);
steps.push('gRPC method chosen from the list');
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
await waitFor(
  `document.querySelector('.response')?.textContent.includes('hello grpc')`,
  'answer of the gRPC call',
);
steps.push('gRPC method called with the schema of a .proto file');
check(driver.running(), 'program still running after the gRPC call');

// --- 33. Environments side by side -------------------------------------------------

// The table is about the collection of the request in front. A value typed
// for "Dev" goes to its file, next to the ones that were there; the secret
// of step 6 is only marked as stored.
await evaluate(goTo('environments'));
await waitFor(`!!document.querySelector('.variable-table')`, 'table of environments');
/** The input of `name` in the column "Dev", as an expression. */
const inDev = (name) => `(() => {
  const heads = [...document.querySelectorAll('.variable-table thead th')];
  const column = heads.findIndex((head) => head.textContent.trim().startsWith('Dev'));
  const row = [...document.querySelectorAll('.variable-table tbody tr')]
    .find((row) => row.querySelector('.variable-table__variable').textContent === '${name}');
  return row?.children[column]?.querySelector('input');
})()`;
check(
  (await evaluate(`${inDev('baseUrl')}?.value`)) === origin,
  'the table shows the value of the environment',
);
await evaluate(`(() => {
  const add = document.querySelectorAll('.environment-area__header .button')[1];
  add.click();
})()`);
await waitFor(`!!document.querySelector('.dialog-host input')`, 'question for the name');
await evaluate(setValue('.dialog-host input', 'region'));
await evaluate(`document.querySelector('.dialog-host [type=submit]').click()`);
await waitFor(`!!${inDev('region')}`, 'new variable in the table');
await evaluate(`(() => {
  const input = ${inDev('region')};
  input.value = 'north';
  input.dispatchEvent(new Event('input', { bubbles: true }));
})()`);
await evaluate(`document.querySelector('.environment-area [type=submit]').click()`);
// "Discard" goes once everything is written.
await waitFor(
  `document.querySelectorAll('.environment-area__header .button').length === 3`,
  'environments saved',
);
const devTable = readFileSync(devFile, 'utf8');
check(
  devTable.includes('region') && devTable.includes('north') && devTable.includes(origin),
  'the value was added to the environment file',
);
check(!devTable.includes(secretValue), 'the secret stays out of the environment file');
check(driver.running(), 'program still running after saving the environments');

// A role below the stage: only its own value goes to its file. It stays
// chosen, so the following steps send with what it takes over from "Dev".
await evaluate(`(() => {
  const head = [...document.querySelectorAll('.variable-table thead th')]
    .find((head) => head.textContent.trim().startsWith('Dev'));
  [...head.querySelectorAll('.icon-button')].at(-1).click();
})()`);
await waitFor(`!!document.querySelector('.dialog-host input')`, 'name of the sub-environment');
await evaluate(setValue('.dialog-host input', 'Customer'));
await evaluate(`document.querySelector('.dialog-host [type=submit]').click()`);
const chosenEnvironment = await waitFor(
  `(() => {
    const select = document.querySelector('.environment-picker__select');
    const text = select?.selectedOptions[0]?.text ?? '';
    return text.includes('Customer') ? text : null;
  })()`,
  'sub-environment chosen',
);
check(chosenEnvironment === 'Dev / Customer', 'the picker shows the full name');
const customerFile = path.join(collectionDir, 'environments', 'customer.toml');
const devId = /^id = "([^"]+)"/m.exec(readFileSync(devFile, 'utf8'))[1];
check(
  readFileSync(customerFile, 'utf8').includes(`parent = "${devId}"`),
  'the file names the environment it belongs to',
);

// --- 33b. Comparing roles ------------------------------------------------------------

// "Dev" may read /admin, its customer may not. Both are sent from a folder of
// their own; the recorded statuses end up in a file for the team.
const rolesFolder = path.join(collectionDir, 'roles');
mkdirSync(rolesFolder);
writeFileSync(
  path.join(rolesFolder, 'admin.toml'),
  `format = "cdog/request"
version = 1
id = "0193a8f2-7c1e-7b40-9d3a-5f2c8e1b4aee"
name = "Admin only"

[request]
method = "GET"
url = "{{baseUrl}}/admin?as={{role}}"
`,
);
const addRole = (file, role) =>
  writeFileSync(
    file,
    `${readFileSync(file, 'utf8')}\n[[variables]]\nname = "role"\nvalue = "${role}"\n`,
  );
addRole(devFile, 'admin');
addRole(customerFile, 'customer');
await evaluate(goTo('requests'));
await chooseFromMenu(
  '.sidebar__collection[aria-label="Shop API"] .sidebar__collection-header .menu-button',
  'reload',
);
await waitFor(
  `[...document.querySelectorAll('.tree-node__name')].some((name) => name.textContent === 'roles')`,
  'folder added on disk',
);
await chooseFromItemMenu('roles', 'compare');
await waitFor(`!!document.querySelector('.comparison-area')`, 'comparison of roles');
await waitFor(
  `document.querySelectorAll('.comparison-area__roles input:checked').length > 0`,
  'roles of the chosen stage',
);
await evaluate(`document.querySelectorAll('.comparison-area__roles input:not(:checked)')
  .forEach((box) => box.click())`);
await evaluate(`document.querySelector('.comparison-area [type=submit]').click()`);
/** The cells of the only row, without their sizes. */
const ROLE_CELLS = `(() => {
  const cells = [...document.querySelectorAll('.comparison-table__result')];
  return document.querySelector('.comparison-area [type=submit]') && cells.length > 1
    ? cells.map((cell) => cell.textContent.replace(/\\s+/g, ' ').trim())
    : null;
})()`;
const roleCells = await waitFor(ROLE_CELLS, 'answers per role');
check(
  roleCells.some((cell) => cell.startsWith('200')) &&
    roleCells.some((cell) => cell.startsWith('403')),
  `roles got different answers (${roleCells.join(' | ')})`,
);
await evaluate(`[...document.querySelectorAll('.comparison-area__header .button')].at(-1).click()`);
await waitFor(
  `[...document.querySelectorAll('.comparison-table__result')].every((cell) => cell.textContent.includes('✓'))`,
  'statuses recorded',
);
const accessFile = readFileSync(path.join(collectionDir, '.access.toml'), 'utf8');
check(
  accessFile.includes('name = "Dev/Customer", status = 403'),
  'the expected statuses are in the collection',
);
check(driver.running(), 'program still running after comparing roles');

// --- 33c. Trying values --------------------------------------------------------------

await evaluate(goTo('requests'));
await chooseFromItemMenu('Admin only', 'try');
await waitFor(
  `document.querySelectorAll('.tries-area optgroup').length > 0`,
  'places of the request',
);
/** The select of the area whose options include `value`. */
const choose = (value) =>
  evaluate(`(() => {
    const has = (select) => [...select.options].some((option) => option.value === ${JSON.stringify(value)});
    const select = [...document.querySelectorAll('.tries-area__form select')].find(has);
    select.value = ${JSON.stringify(value)};
    select.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
await choose('{"kind":"query","index":0}');
await choose('list');
await waitFor(`!!document.querySelector('.tries-area textarea')`, 'list of values');
await evaluate(setValue('.tries-area textarea', 'guest\nadmin\ncustomer'));
await evaluate(`document.querySelector('.tries-area [type=submit]').click()`);
const triedRows = await waitFor(
  `(() => {
    const rows = [...document.querySelectorAll('.tries-table__row')];
    return document.querySelector('.tries-area [type=submit]') && rows.length === 3
      ? rows.map((row) => row.textContent.replace(/\\s+/g, ' ').trim())
      : null;
  })()`,
  'answers per value',
);
check(
  triedRows[0].includes('403') && triedRows[1].includes('200') && triedRows[2].includes('403'),
  `every value was tried (${triedRows.join(' | ')})`,
);
check(driver.running(), 'program still running after trying values');

// --- 34. A test from a value of the response -----------------------------------------

await evaluate(goTo('requests'));
await waitFor(`!!document.querySelector('.url-bar__input')`, 'request again');
await send('{{baseUrl}}/echo');
await waitFor(
  `document.querySelector('.response-body__text')?.textContent.includes('"method"')`,
  'request sent with the variables of "Dev" in its sub-environment',
);
await send(okUrl);
await waitFor(
  `document.querySelector('.response-body__text .cm-content')?.textContent.includes('"price"')`,
  'JSON response',
);
/** A click with the mouse on a text in the response, as far as a page can do it. */
const clickValue = (value) =>
  evaluate(`(() => {
  const walker = document.createTreeWalker(
    document.querySelector('.response-body__text .cm-content'), NodeFilter.SHOW_TEXT);
  while (walker.nextNode() && !walker.currentNode.data.includes('${value}'));
  const number = walker.currentNode.parentElement;
  const range = document.createRange();
  range.selectNodeContents(walker.currentNode);
  const box = range.getBoundingClientRect();
  const at = { bubbles: true, cancelable: true, button: 0, detail: 1,
    clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 };
  number.dispatchEvent(new MouseEvent('mousedown', { ...at, buttons: 1 }));
  number.dispatchEvent(new MouseEvent('mouseup', at));
})()`);
await clickValue('1.10');
const chosenValue = await waitFor(text('.response-body__chosen'), 'chosen value');
check(/price.*1\.10/.test(chosenValue), `the clicked value is offered: ${chosenValue}`);
await evaluate(`document.querySelector('.response-body__value .button').click()`);
await waitFor(`!!document.querySelector('.response-body__done')`, 'test added');
await send(okUrl);
const testCount = await waitFor(text('.response__count--passed'), 'passed test');
check(testCount === '1/1', 'the test made from the value passed');
// XML: indented, and its values can be used too.
await send(`${origin}/xml`);
await waitFor(
  `[...document.querySelectorAll('.response-body__text .cm-line')]
    .some((line) => line.textContent === '  <s:price>4.20</s:price>')`,
  'indented XML response',
);
await clickValue('4.20');
const chosenXml = await waitFor(text('.response-body__chosen'), 'chosen XML value');
check(/\/Order\/price.*4\.20/.test(chosenXml), `the clicked XML value is offered: ${chosenXml}`);
/** Opens a section of the request by its title. */
const openSection = (title) =>
  evaluate(`[...document.querySelectorAll('.request-editor__section')]
    .find((section) => section.textContent.trim().startsWith('${title}')).click()`);
await evaluate(`document.querySelectorAll('.request-editor__section')[6].click()`);
await waitFor(`document.querySelectorAll('.scripts-editor .cm-content').length === 2`, 'scripts');
const ownScript = await evaluate(
  `[...document.querySelectorAll('.scripts-editor')[0].querySelectorAll('.cm-content')[1]
    .querySelectorAll('.cm-line')].map((line) => line.textContent).join('\\n')`,
);
await evaluate(setScript(1, "res.xml().find('"));
const paths = await waitFor(
  `document.querySelector('.cm-tooltip-autocomplete')?.textContent ?? null`,
  'paths of the XML response',
);
check(paths.includes('/Order/price'), `paths of the XML response are suggested: ${paths}`);
await evaluate(setScript(1, ownScript));
await openSection('Body');
await waitFor(`!!document.querySelector('.body-editor__kind')`, 'body editor');
await evaluate(`document.querySelector('.body-editor__kind input[value=text]').click()`);
await waitFor(`!!document.querySelector('.body-editor .cm-content')`, 'text body');
await evaluate(`(() => {
  document.querySelector('.body-editor .cm-content').focus();
  document.execCommand('insertText', false, '<a><b></a>');
})()`);
const xmlHint = await waitFor(text('.body-editor__problem'), 'hint at invalid XML');
check(/XML: \d+:\d+ \S/.test(xmlHint), `invalid XML in the body is pointed out: ${xmlHint}`);
await evaluate(`document.querySelector('.body-editor__kind input[value=none]').click()`);
await send(okUrl);
check(driver.running(), 'program still running after the test');

// --- 35. Projects -----------------------------------------------------------------------

/** Chooses an entry of the project menu in the header. */
const projectMenu = async (item) => {
  await evaluate(`document.querySelector('.app-header .menu-button').click()`);
  await waitFor(`!!document.querySelector('.menu [data-item="${item}"]')`, `menu entry ${item}`);
  await evaluate(`document.querySelector('.menu [data-item="${item}"]').click()`);
};
const treeHas = (name) =>
  `[...document.querySelectorAll('.sidebar__collection-name')].some((entry) => entry.textContent === '${name}')`;

await projectMenu('project');
await waitFor(`${treeHas('Stock API')} && !${treeHas('Shop API')}`, 'only the project');
steps.push('choosing a project opens its collections and hides the others');

// Someone else adds a collection; the window gets the focus again.
const shopPath = path.relative(projectDir, collectionDir).replaceAll('\\', '/');
writeFileSync(
  projectFile,
  readFileSync(projectFile, 'utf8').replace('"stock",', `"stock",\n    "${shopPath}",`),
);
await evaluate(`window.dispatchEvent(new Event('focus'))`);
await waitFor(`${treeHas('Stock API')} && ${treeHas('Shop API')}`, 'collection added on disk');
steps.push('a changed project file is taken over');

// Take one out through its menu.
await evaluate(`(() => {
  const header = [...document.querySelectorAll('.sidebar__collection-header')]
    .find((entry) => entry.textContent.includes('Stock API'));
  header.querySelector('.menu-button').click();
})()`);
await waitFor(`!!document.querySelector('.menu [data-item="leave-project"]')`, 'entry to remove');
await evaluate(`document.querySelector('.menu [data-item="leave-project"]').click()`);
await waitFor(`!${treeHas('Stock API')}`, 'collection taken out');
const projectText = readFileSync(projectFile, 'utf8');
check(
  !projectText.includes('"stock"') && projectText.includes(`"${shopPath}"`),
  'the project file lists the remaining collection',
);
await projectMenu('no-project');
await waitFor(`${treeHas('Stock API')} && ${treeHas('Shop API')}`, 'all collections again');

// Fold a collection, rename it, unfold it again by opening its page.
const stock = `[...document.querySelectorAll('.sidebar__collection')].find((entry) => /^(Stock API|Warehouse)$/.test(entry.getAttribute('aria-label')))`;
await evaluate(`${stock}.querySelector('.sidebar__collection-header .fold-button').click()`);
await waitFor(`!${stock}.querySelector('.sidebar__tree')`, 'collection folded');
await evaluate(`${stock}.querySelector('.sidebar__collection-header .menu-button').click()`);
await waitFor(`!!document.querySelector('.menu [data-item="rename"]')`, 'entry to rename');
await evaluate(`document.querySelector('.menu [data-item="rename"]').click()`);
await waitFor(`!!document.querySelector('.dialog-host__input')`, 'question for the name');
await evaluate(setValue('.dialog-host__input', 'Warehouse'));
await evaluate(`document.querySelector('.dialog-host [type=submit]').click()`);
await waitFor(treeHas('Warehouse'), 'collection renamed');
await evaluate(`${stock}.querySelector('.sidebar__collection-name').click()`);
await waitFor(`!!${stock}.querySelector('.sidebar__tree')`, 'collection unfolded');
steps.push('collections fold and can be renamed');
check(driver.running(), 'program still running after projects');

// Dynamic values need no definition.
await pressCtrl('n', 'KeyN');
await waitFor(`document.querySelector('.url-bar__input')?.value === ''`, 'empty request');
// Time with a shift, a time zone and a format of its own, suggested while typing.
await evaluate(setValue('.url-bar__input', `${echoUrl}?at={{$no`));
await waitFor(
  `[...document.querySelectorAll('.variable-field__option')].some((o) => /^\\$now\\s*\\d{4}-\\d\\d-\\d\\dT/.test(o.textContent.trim()))`,
  'the current time suggested with its value',
);
await send(`${echoUrl}?at={{$now -1d +2h utc}}&year={{$today Europe/Berlin 'yyyy'}}`);
await waitFor(
  `/at=\\d{4}-\\d\\d-\\d\\dT\\d\\d:\\d\\d:\\d\\d&year=\\d{4}/.test(document.querySelector('.response__panel')?.textContent ?? '')`,
  'shifted time sent',
);
steps.push('the time is filled in with shift, time zone and format');

// The mouse on a field or on a variable in the body shows its value.
await evaluate(setValue('.url-bar__input', `${echoUrl}?at={{$today}}&x={{nobody}}`));
await evaluate(
  `document.querySelector('.url-bar__input').dispatchEvent(new PointerEvent('pointerenter'))`,
);
const popup = await waitFor(
  `document.querySelector('.variable-popup')?.textContent ?? null`,
  'popup with the variables of the URL',
);
check(/\$today.*\d{4}-\d\d-\d\d.*nobody/s.test(popup), 'the popup names value and variable');
await evaluate(
  `document.querySelector('.url-bar__input').dispatchEvent(new PointerEvent('pointerleave'))`,
);
await waitFor(`!document.querySelector('.variable-popup')`, 'popup gone');
await evaluate(`[...document.querySelectorAll('.request-editor__section')]
  .find((section) => section.textContent.trim().startsWith('Body')).click()`);
await waitFor(`!!document.querySelector('input[name=body-kind][value=json]')`, 'body section');
await evaluate(`document.querySelector('input[name=body-kind][value=json]').click()`);
await waitFor(`!!document.querySelector('.body-editor .cm-content')`, 'body editor');
await evaluate(`(() => {
  document.querySelector('.body-editor .cm-content').focus();
  document.execCommand('insertText', false, '{"day": "{{$toda');
})()`);
await waitFor(
  `document.querySelector('.cm-tooltip-autocomplete')?.textContent.includes('$today')`,
  'variables suggested in the body',
);
await evaluate(`(() => {
  const content = document.querySelector('.body-editor .cm-content');
  content.focus();
  document.execCommand('selectAll');
  document.execCommand('insertText', false, '{"day": "{{$today}}"}');
})()`);
await waitFor(`!!document.querySelector('.body-editor .cm-variable')`, 'variable in the body');
await evaluate(`(() => {
  const variable = document.querySelector('.body-editor .cm-variable');
  const { left, top, width, height } = variable.getBoundingClientRect();
  const at = { clientX: left + width / 2, clientY: top + height / 2, bubbles: true };
  variable.dispatchEvent(new MouseEvent('mousemove', at));
})()`);
await waitFor(
  `/\\$today.*\\d{4}-\\d\\d-\\d\\d/.test(document.querySelector('.cm-variable-info')?.textContent ?? '')`,
  'value of the variable in the body',
);
steps.push('the mouse shows what a variable stands for');

// The list of the built-in values where variables are edited.
await evaluate(`[...document.querySelectorAll('.request-editor__section')]
  .find((section) => /^Variable/.test(section.textContent.trim())).click()`);
await waitFor(`!!document.querySelector('.built-in summary')`, 'built-in values');
await evaluate(`document.querySelector('.built-in summary').click()`);
await waitFor(
  `document.querySelectorAll('.built-in__item').length > 5`,
  'built-in values with what they give now',
);
steps.push('the built-in values are listed');
await pressCtrl('n', 'KeyN');
await waitFor(`document.querySelector('.url-bar__input')?.value === ''`, 'empty request');

await send(`${echoUrl}?id={{$uuid}}&at={{$timestamp}}`);
await waitFor(
  `/id=[0-9a-f]{8}-[0-9a-f-]{27}&at=\\d{10}/.test(document.querySelector('.response__panel')?.textContent ?? '')`,
  'dynamic values sent',
);
steps.push('dynamic values are filled in');

// The same request again: only the id (and maybe the time) differs.
await evaluate(`document.querySelector('.url-bar button[type=submit]').click()`);
await waitFor(`!!document.querySelector('.response__tab:last-child')`, 'response tabs');
await sleep(500);
await evaluate(`document.querySelector('.response__tab:last-child').click()`);
await waitFor(
  `document.querySelectorAll('.comparison__line--removed').length > 0 && document.querySelectorAll('.comparison__line--added').length > 0`,
  'differences to the response before',
);
steps.push('two responses are compared');

// Tabs by keyboard: close one, get it back.
const tabCount = () => evaluate(`document.querySelectorAll('.tab-bar__tab').length`);
await pressCtrl('n', 'KeyN');
await waitFor(`document.querySelector('.url-bar__input')?.value === ''`, 'empty request');
await evaluate(setValue('.url-bar__input', 'http://localhost/closed-by-mistake'));
const tabsBefore = await tabCount();
await pressCtrl('w', 'KeyW');
await waitFor(
  `document.querySelectorAll('.tab-bar__tab').length === ${tabsBefore - 1}`,
  'tab closed with Ctrl+W',
);
await evaluate(
  `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'T', ctrlKey: true, shiftKey: true }))`,
);
await waitFor(
  `document.querySelector('.url-bar__input')?.value === 'http://localhost/closed-by-mistake'`,
  'closed tab again',
);
steps.push('tabs close with the keyboard and come back');

// The line beside the sidebar.
const sidebarWidth = `document.querySelector('.sidebar').getBoundingClientRect().width`;
await evaluate(`document.querySelector('.splitter--vertical')
  .dispatchEvent(new KeyboardEvent('keydown', { key: 'Home', bubbles: true }))`);
await waitFor(`Math.abs(${sidebarWidth} - 180) < 2`, 'narrow sidebar');
await evaluate(`document.querySelector('.splitter--vertical')
  .dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))`);
await waitFor(`${sidebarWidth} > 200`, 'sidebar as designed');
const shareOfRequest = `document.querySelector('.workspace-page__draft').clientHeight / document.querySelector('.workspace-page__editor').clientHeight`;
await evaluate(`document.querySelector('.splitter--horizontal')
  .dispatchEvent(new KeyboardEvent('keydown', { key: 'End', bubbles: true }))`);
await waitFor(`${shareOfRequest} > 0.5`, 'high request');
await evaluate(`document.querySelector('.splitter--horizontal')
  .dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))`);
steps.push('the areas of the window can be resized');

// Closing the window with an unsaved collection: asks, stays, then ends.
// WebDriver on Linux cannot press the window's close button.
if (driver.closeWindow) {
  const before = await evaluate(collectionCount);
  await chooseFromMenu('.sidebar__toolbar .menu-button', 'import', 'import-url');
  await waitFor(`!!document.querySelector('.dialog-host__input')`, 'question for the URL');
  await evaluate(setValue('.dialog-host__input', `${origin}/spec/openapi.json`));
  await evaluate(`document.querySelector('.dialog-host [type=submit]').click()`);
  await waitFor(`${collectionCount} > ${before}`, 'unsaved collection');
  await waitFor(`!document.querySelector('.dialog-host')`, 'import finished');
  driver.closeWindow();
  await waitFor(`!!document.querySelector('.dialog-host__items')`, 'question before closing');
  await evaluate(`document.querySelector('.dialog-host__actions .button').click()`);
  await sleep(500);
  check(driver.running(), 'the program stays open after cancelling');
  driver.closeWindow();
  await waitFor(`!!document.querySelector('.dialog-host__items')`, 'question again');
  // The window ends with the click, so there may be no answer to it.
  void evaluate(`document.querySelector('.dialog-host [type=submit]').click()`);
  for (let i = 0; i < 40 && driver.running(); i++) await sleep(250);
  check(!driver.running(), 'the program ends after confirming');
  steps.push('closing the window asks about an unsaved collection');
}

finish(null);
