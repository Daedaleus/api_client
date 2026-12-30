// Takes the screenshots of the README (docs/images): starts the real program
// with the demo collection next to this file, its own temporary settings and
// a local server that plays the demo's API. Windows only.
//
//   mise run screenshots

import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { sleep } from './drivers/util.mjs';

if (process.platform !== 'win32') {
  console.log('Screenshots are only taken on Windows for now.');
  process.exit(0);
}
const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '../../..');
const IMAGES = path.join(ROOT, 'docs', 'images');
const SIZE = { width: 1280, height: 1000 };

/** The answers of the demo's API: method and path to status and body. */
const ANSWERS = {
  'POST /sign-in': [200, { token: 'demo' }],
  'POST /orders': [
    201,
    {
      id: 'ord_4711',
      status: 'confirmed',
      customer: { name: 'Ada', loyaltyPoints: 128 },
      items: [
        { tea: 'Sencha', grams: 100, price: 9.5 },
        { tea: 'Genmaicha', grams: 250, price: 22.0 },
      ],
      total: 31.5,
      currency: 'EUR',
      express: true,
      deliveryDate: '2027-01-04',
    },
  ],
  'DELETE /orders/ord_4711': [204, null],
};

// The app uses this server as its proxy, so the demo can show a readable
// address that does not exist.
const server = http.createServer((request, response) => {
  const { pathname } = new URL(request.url, 'http://localhost');
  const [status, body] = ANSWERS[`${request.method} ${pathname}`] ?? [404, {}];
  request.resume().on('end', async () => {
    await sleep(40);
    response.writeHead(status, body ? { 'Content-Type': 'application/json' } : {});
    response.end(body ? JSON.stringify(body) : undefined);
  });
});
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));

const data = mkdtempSync(path.join(os.tmpdir(), 'api-client-screenshots-'));
const collection = path.join(data, 'tea-shop');
cpSync(path.join(HERE, 'demo', 'tea-shop'), collection, { recursive: true });
writeFileSync(
  path.join(data, 'settings.toml'),
  `format = "api-client/settings"
version = 1

[proxy]
mode = "manual"
url = "http://127.0.0.1:${server.address().port}"
`,
);

const environment = { ...process.env };
delete environment.API_CLIENT_IDENTITY;
const { start } = await import('./drivers/devtools.mjs');
let driver;
try {
  driver = await start({
    program: path.join(ROOT, 'target', 'release', 'api-client.exe'),
    dataDir: data,
    onOutput: () => {},
    env: {
      ...environment,
      // Never asks GitHub; without a redirect there is no hint in the pictures.
      API_CLIENT_LATEST_RELEASE: `http://127.0.0.1:${server.address().port}/`,
      API_CLIENT_IDENTITY_FILE: path.join(data, 'identity.txt'),
      API_CLIENT_DATA_DIR: data,
      API_CLIENT_CONFIG_DIR: data,
    },
  });
  mkdirSync(IMAGES, { recursive: true });
  await takeScreenshots(driver);
} finally {
  driver?.stop();
  server.close();
  // WebView2 may hold files a moment longer; leftovers in %TEMP% are harmless.
  rmSync(data, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
process.exit(0);

async function takeScreenshots({ evaluate, screenshot }) {
  const waitFor = async (expression) => {
    for (let attempt = 0; attempt < 60; attempt++) {
      if (await evaluate(expression)) return;
      await sleep(250);
    }
    throw new Error(`never true: ${expression}`);
  };
  const click = async (expression) => {
    await waitFor(`!!${expression}`);
    await evaluate(`${expression}.click()`);
  };
  /** One picture per theme, e.g. `request-light.png`. */
  const shoot = async (name) => {
    for (const theme of ['light', 'dark']) {
      const png = await screenshot({ ...SIZE, theme });
      writeFileSync(path.join(IMAGES, `${name}-${theme}.png`), png);
      console.log(`  ✓ ${name}-${theme}.png`);
    }
  };

  await waitFor(`!!document.querySelector('.start-page')`);
  await evaluate(`(() => {
    localStorage.setItem('locale', 'en');
    localStorage.setItem('openCollections', ${JSON.stringify(JSON.stringify([collection]))});
    setTimeout(() => location.reload(), 0);
  })()`);
  const entry = (name) =>
    `[...document.querySelectorAll('.tree-node__main')].find((node) => node.textContent.includes('${name}'))`;
  await click(entry('Create order'));
  await waitFor(`document.querySelector('.request-editor__input')?.value === 'Create order'`);
  await evaluate(`(() => {
    const select = document.querySelector('.environment-picker__select');
    select.value = [...select.options].find((option) => option.text === 'Staging').value;
    select.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  const body = 2;
  await click(`document.querySelectorAll('.request-editor__section')[${body}]`);
  await click(`document.querySelector('.url-bar button[type=submit]')`);
  await waitFor(`!!document.querySelector('.response__status--success')`);
  await shoot('request');

  await click(`document.querySelector('.sidebar__collection-header .menu-button')`);
  await click(`document.querySelector('.menu [data-item="flows"]')`);
  await click(`document.querySelector('.flow-area__flow')`);
  await waitFor(`!!document.querySelector('.flow-area .cm-content')`);
  await click(`document.querySelector('.flow-area__header .button--primary')`);
  await waitFor(
    `!!document.querySelector('.flow-results') && !!document.querySelector('.flow-area__header .button--primary')`,
  );
  await evaluate(`document.querySelector('.flow-results details').open = true`);
  await shoot('flow');
}
