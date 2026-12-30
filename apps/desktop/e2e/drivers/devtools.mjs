// Drives the program on Windows through the Chrome DevTools Protocol of
// WebView2 (its debugging port). Same interface as webdriver.mjs.

import { spawn, spawnSync } from 'node:child_process';
import { freePort, sleep } from './util.mjs';

/** A fresh machine needs a while to set up the WebView2 profile. */
const WINDOW_TIMEOUT_MS = 120_000;

/**
 * Starts `program` and connects to its window; throws if none appears.
 *
 * WebView2 refuses to share a data folder between instances started with
 * different options, so the program gets its own (`dataDir`); without it the
 * test would fail while the app is open on the same machine.
 */
export async function start({ program, env, dataDir, onOutput }) {
  const debugPort = await freePort();
  let exitCode = null;
  let startError = null;
  const app = spawn(program, [], {
    env: {
      ...env,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${debugPort}`,
      WEBVIEW2_USER_DATA_FOLDER: dataDir,
    },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  app.stdout.on('data', onOutput);
  app.stderr.on('data', onOutput);
  app.on('error', (error) => (startError = error));
  app.on('exit', (code) => (exitCode = code));

  const running = () => exitCode === null;
  /** Ends the program and its WebView2 helper processes (the whole tree). */
  const stop = () => {
    if (app.pid && running()) {
      spawnSync('taskkill', ['/pid', String(app.pid), '/t', '/f'], { stdio: 'ignore' });
    }
  };

  /** Closes the window like its close button; the program may ask first. */
  const closeWindow = () => {
    spawnSync('powershell', [
      '-NoProfile',
      '-Command',
      `(Get-Process -Id ${app.pid}).CloseMainWindow()`,
    ]);
  };

  try {
    const page = await findPage();
    const call = await connect(page.webSocketDebuggerUrl);
    return {
      running,
      stop,
      closeWindow,
      evaluate: evaluateWith(call),
      pressCtrl: pressCtrlWith(call),
      screenshot: screenshotWith(call),
    };
  } catch (error) {
    stop();
    throw error;
  }

  async function findPage() {
    let lastProbe = 'no answer yet';
    const started = Date.now();
    while (Date.now() - started < WINDOW_TIMEOUT_MS) {
      await sleep(250);
      if (startError) throw new Error(`cannot start ${program}: ${startError.message}`);
      if (!running()) throw new Error(`program exited during start (code ${exitCode})`);
      try {
        const targets = await (await fetch(`http://127.0.0.1:${debugPort}/json`)).json();
        const page = targets.find((target) => target.type === 'page');
        if (page) return page;
        lastProbe = `targets: ${JSON.stringify(targets.map((target) => target.type))}`;
      } catch (error) {
        // WebView2 not up yet
        lastProbe = `debug port: ${error.cause?.code ?? error.message}`;
      }
    }
    console.log(webviewDiagnostics());
    throw new Error(`no window after ${WINDOW_TIMEOUT_MS / 1000} s (${lastProbe})`);
  }
}

/** Opens the DevTools connection; the result sends one protocol call. */
async function connect(url) {
  const socket = new WebSocket(url);
  await new Promise((resolve) => socket.addEventListener('open', resolve));
  let nextId = 0;
  const waiting = new Map();
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    // Only answers to our own calls carry a numeric id; events are ignored.
    if (typeof message.id !== 'number' || !waiting.has(message.id)) return;
    const reply = waiting.get(message.id);
    waiting.delete(message.id);
    reply(message);
  });
  return (method, params) =>
    new Promise((resolve) => {
      const id = ++nextId;
      waiting.set(id, resolve);
      socket.send(JSON.stringify({ id, method, params }));
    });
}

const evaluateWith = (call) => async (expression) => {
  const message = await call('Runtime.evaluate', {
    expression,
    returnByValue: true,
    awaitPromise: true,
  });
  return message.result?.result?.value;
};

const pressCtrlWith = (call) => async (key, code) => {
  for (const type of ['rawKeyDown', 'keyUp']) {
    await call('Input.dispatchKeyEvent', {
      type,
      // Modifier 2 = Ctrl.
      modifiers: 2,
      key,
      code,
      windowsVirtualKeyCode: key === 'Enter' ? 13 : key.toUpperCase().charCodeAt(0),
    });
  }
};

/** A PNG of the page in the given size (sharp on high-resolution displays) and theme. */
const screenshotWith =
  (call) =>
  async ({ width, height, theme }) => {
    await call('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: 2,
      mobile: false,
    });
    await call('Emulation.setScrollbarsHidden', { hidden: true });
    await call('Emulation.setEmulatedMedia', {
      features: [{ name: 'prefers-color-scheme', value: theme }],
    });
    // Transitions and the layout in the new size.
    await sleep(500);
    const { result } = await call('Page.captureScreenshot', {
      format: 'webp',
      quality: 90,
    });
    return Buffer.from(result.data, 'base64');
  };

/**
 * What WebView2 is doing when no window shows up: its processes with their
 * start options, the ports they listen on, the session and the installed
 * runtime version.
 */
function webviewDiagnostics() {
  const script = `
    $ErrorActionPreference = 'SilentlyContinue'
    "--- session: $([Environment]::UserInteractive) interactive, session id $((Get-Process -Id $PID).SessionId)"
    "--- WebView2 runtime:"
    Get-ItemProperty 'HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' | ForEach-Object pv
    "--- program and WebView2 processes:"
    $procs = Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 'cdog.exe' -or ($_.Name -eq 'msedgewebview2.exe' -and $_.CommandLine -match 'cdog') }
    $procs | ForEach-Object { "{0} pid {1} parent {2}: {3}" -f $_.Name, $_.ProcessId, $_.ParentProcessId, ($_.CommandLine -replace '\\s+', ' ').Substring(0, [Math]::Min(400, ($_.CommandLine -replace '\\s+', ' ').Length)) }
    "--- listening ports of these processes:"
    Get-NetTCPConnection -State Listen | Where-Object { $_.OwningProcess -in $procs.ProcessId } | ForEach-Object { "{0}:{1} pid {2}" -f $_.LocalAddress, $_.LocalPort, $_.OwningProcess }
  `;
  const result = spawnSync('powershell', ['-NoProfile', '-Command', script], { encoding: 'utf8' });
  return `--- diagnostics ---\n${result.stdout}${result.stderr}`;
}
