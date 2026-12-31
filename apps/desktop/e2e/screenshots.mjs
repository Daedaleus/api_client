// Takes the screenshots of the README and the manual (docs/images), in both
// languages and themes: starts the real program with the demo project next to
// this file, its own temporary settings and a local server that plays the
// demo's API. Windows only.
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
const SIZE = { width: 1280, height: 900 };
const LANGUAGES = ['en', 'de'];

/** The answers of the demo's API: method and path to status and body. */
const ANSWERS = {
  'GET /teas': [200, [{ id: 12, name: 'Sencha', origin: 'Japan' }]],
  'GET /teas/12': [200, { id: 12, name: 'Sencha', origin: 'Japan', price: 9.5 }],
  'POST /graphql': [200, { data: { teas: [{ name: 'Sencha', origin: 'Japan' }] } }],
  'POST /stock': [
    200,
    `<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/"><soap:Body><GetStockResponse xmlns="urn:tea-shop"><tea>Sencha</tea><grams>4200</grams><warehouse code="HAM">Hamburg</warehouse></GetStockResponse></soap:Body></soap:Envelope>`,
  ],
  'POST /sign-in': [200, { token: 'demo' }],
  'POST /orders': [
    201,
    {
      id: 'ord_4711',
      status: 'confirmed',
      recipient: { name: 'Ada', loyaltyPoints: 128 },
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
    const xml = typeof body === 'string';
    const type = xml ? 'text/xml; charset=utf-8' : 'application/json';
    response.writeHead(status, body ? { 'Content-Type': type } : {});
    response.end(xml || !body ? body : JSON.stringify(body));
  });
});
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));

const data = mkdtempSync(path.join(os.tmpdir(), 'cdog-screenshots-'));
const project = path.join(data, 'work');
cpSync(path.join(HERE, 'demo'), project, { recursive: true });
writeFileSync(
  path.join(data, 'settings.toml'),
  `format = "cdog/settings"
version = 1

[proxy]
mode = "manual"
url = "http://127.0.0.1:${server.address().port}"
`,
);

const environment = { ...process.env };
delete environment.CDOG_IDENTITY;
const { start } = await import('./drivers/devtools.mjs');
let driver;
try {
  driver = await start({
    program: path.join(ROOT, 'target', 'release', 'cdog.exe'),
    dataDir: data,
    onOutput: () => {},
    env: {
      ...environment,
      // Never asks GitHub; without a redirect there is no hint in the pictures.
      CDOG_LATEST_RELEASE: `http://127.0.0.1:${server.address().port}/`,
      CDOG_IDENTITY_FILE: path.join(data, 'identity.txt'),
      CDOG_DATA_DIR: data,
      CDOG_CONFIG_DIR: data,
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
  const area = (name) => click(`document.querySelector('[data-area=${name}]')`);
  const openRequest = async (name) => {
    await click(
      `[...document.querySelectorAll('.tree-node__main')].find((node) => node.textContent.includes('${name}'))`,
    );
    await waitFor(`document.querySelector('.request-editor__input')?.value === '${name}'`);
    const body = 2;
    await click(`document.querySelectorAll('.request-editor__section')[${body}]`);
  };
  const send = async () => {
    await click(`document.querySelector('.url-bar button[type=submit]')`);
    await waitFor(`!!document.querySelector('.response__status--success')`);
  };
  /** A click with the mouse on a text in the response. */
  const clickInResponse = (value) =>
    evaluate(`(() => {
      const content = document.querySelector('.response-body__text .cm-content');
      const texts = document.createTreeWalker(content, NodeFilter.SHOW_TEXT);
      while (texts.nextNode() && !texts.currentNode.data.includes('${value}'));
      const range = document.createRange();
      range.selectNodeContents(texts.currentNode);
      const box = range.getBoundingClientRect();
      const at = { bubbles: true, cancelable: true, button: 0, detail: 1,
        clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 };
      for (const type of ['mousedown', 'mouseup', 'click']) {
        texts.currentNode.parentElement.dispatchEvent(new MouseEvent(type, at));
      }
    })()`);
  const chooseEnvironment = (name) =>
    evaluate(`(() => {
      const select = document.querySelector('.environment-picker__select');
      select.value = [...select.options].find((option) => option.text.trim() === '${name}').value;
      select.dispatchEvent(new Event('change', { bubbles: true }));
    })()`);

  for (const language of LANGUAGES) {
    /** One picture per theme, e.g. `request-light.webp`, `request-light.de.webp`. */
    const shoot = async (name) => {
      // No ring around what was clicked last.
      await evaluate(`document.activeElement?.blur()`);
      for (const theme of ['light', 'dark']) {
        const file = `${name}-${theme}${language === 'en' ? '' : `.${language}`}.webp`;
        writeFileSync(path.join(IMAGES, file), await screenshot({ ...SIZE, theme }));
        console.log(`  ✓ ${file}`);
      }
    };
    await waitFor(`!!document.querySelector('.navigation-rail')`);
    // Starts with nothing open but the project; the mark tells the old page from the new one.
    await evaluate(`(() => {
      window.beforeReload = true;
      addEventListener('pagehide', () => {
        localStorage.clear();
        localStorage.setItem('locale', '${language}');
        localStorage.setItem('currentProject', ${JSON.stringify(JSON.stringify(project))});
      });
      setTimeout(() => location.reload(), 0);
    })()`);
    await waitFor(
      `!window.beforeReload && document.querySelectorAll('.sidebar__collection-header').length === 2`,
    );
    // The temporary folder names the user of this computer.
    await evaluate(`(() => {
      const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      while (texts.nextNode()) {
        const node = texts.currentNode;
        node.data = node.data.replace(${JSON.stringify(project)}, 'C:\\\\work\\\\tea-shop');
      }
    })()`);
    if (await evaluate(`document.body.innerText.includes(${JSON.stringify(os.tmpdir())})`)) {
      throw new Error('a picture would show a personal path');
    }
    await shoot('start');

    await openRequest('Create order');
    await chooseEnvironment('Staging');
    await send();
    await shoot('request');

    // The mouse rests on the URL.
    await evaluate(
      `document.querySelector('.url-bar__input').dispatchEvent(new PointerEvent('pointerenter'))`,
    );
    await waitFor(`!!document.querySelector('.variable-popup')`);
    await shoot('variables');
    await evaluate(
      `document.querySelector('.url-bar__input').dispatchEvent(new PointerEvent('pointerleave'))`,
    );

    await area('flows');
    await click(`document.querySelector('.flow-area__flow')`);
    await waitFor(`!!document.querySelector('.flow-area .cm-content')`);
    await click(`document.querySelector('.flow-area__header .button--primary')`);
    await waitFor(
      `!!document.querySelector('.flow-results details') && !!document.querySelector('.flow-area__header .button--primary')`,
    );
    await evaluate(`document.querySelector('.flow-results details').open = true`);
    await shoot('flow');

    await area('runs');
    await click(`document.querySelector('.run-area [type=submit]')`);
    await waitFor(
      `!!document.querySelector('.run-area [type=submit]') && document.querySelectorAll('.run-table tbody tr').length === 6`,
    );
    await click(`document.querySelectorAll('.run-table__result')[5]`);
    await waitFor(`!!document.querySelector('.run-details')`);
    await shoot('runs');

    await area('environments');
    await waitFor(`!!document.querySelector('.environment-area')`);
    await shoot('environments');

    await area('requests');
    await openRequest('GetStock');
    await send();
    await clickInResponse('4200');
    await waitFor(`!!document.querySelector('.response-body__chosen')`);
    await shoot('soap');
  }
}
