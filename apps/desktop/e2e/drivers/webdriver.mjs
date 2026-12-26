// Drives the program on Linux through WebDriver: `tauri-driver` starts
// WebKitWebDriver, which starts the program. Same interface as devtools.mjs.
//
// Needs tauri-driver (mise.toml) and WebKitWebDriver (Debian/Ubuntu package
// webkitgtk-webdriver, formerly webkit2gtk-driver) in the PATH, and a display
// (in CI: xvfb-run).

import { spawn } from 'node:child_process';
import { readFileSync, readdirSync, readlinkSync } from 'node:fs';
import path from 'node:path';
import { freePort, sleep } from './util.mjs';

const DRIVER_TIMEOUT_MS = 20_000;
/** One command, including the start of the program and long scripts. */
const COMMAND_TIMEOUT_MS = 60_000;
const SCRIPT_TIMEOUT_MS = 30_000;

/** Key values of the WebDriver specification. */
const CONTROL_KEY = '\uE009';
const ENTER_KEY = '\uE007';

/** Starts `program` through the driver; throws if no window appears. */
export async function start({ program, env, dataDir, onOutput }) {
  const port = await freePort();
  let driverError = null;
  // A process group of its own, so stop() reaches everything it started.
  const driver = spawn(
    'tauri-driver',
    ['--port', String(port), '--native-port', String(await freePort())],
    {
      detached: true,
      env: {
        ...env,
        // WebKitGTK keeps its data (localStorage, cache) below these folders;
        // the user's own must not be touched.
        XDG_DATA_HOME: path.join(dataDir, 'xdg-data'),
        XDG_CACHE_HOME: path.join(dataDir, 'xdg-cache'),
      },
      stdio: ['ignore', 'pipe', 'pipe'],
    },
  );
  driver.stdout.on('data', onOutput);
  driver.stderr.on('data', onOutput);
  driver.on('error', (error) => (driverError = `cannot start tauri-driver: ${error.message}`));
  driver.on('exit', (code) => (driverError ??= `tauri-driver exited (code ${code})`));

  let appPid = null;
  const running = () => appPid !== null && isRunning(appPid);
  const stop = () => {
    if (appPid !== null && isRunning(appPid)) kill(appPid);
    if (driver.pid) kill(-driver.pid);
  };

  const base = `http://127.0.0.1:${port}`;
  try {
    await driverReady();
    const { sessionId } = await command(`${base}/session`, {
      capabilities: { alwaysMatch: { 'tauri:options': { application: program } } },
    });
    const session = `${base}/session/${sessionId}`;
    appPid = findProcess(program);
    if (appPid === null) throw new Error('program exited during start');
    await command(`${session}/timeouts`, { script: SCRIPT_TIMEOUT_MS });
    return { running, stop, evaluate: evaluateIn(session), pressCtrl: pressCtrlIn(session) };
  } catch (error) {
    stop();
    throw error;
  }

  async function driverReady() {
    const started = Date.now();
    while (Date.now() - started < DRIVER_TIMEOUT_MS) {
      if (driverError) throw new Error(driverError);
      try {
        await fetch(`${base}/status`);
        return;
      } catch {
        await sleep(100);
      }
    }
    throw new Error(`tauri-driver does not answer after ${DRIVER_TIMEOUT_MS / 1000} s`);
  }
}

/** Sends one WebDriver command and returns its value. */
async function command(url, body) {
  const response = await fetch(url, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(COMMAND_TIMEOUT_MS),
  });
  const { value } = await response.json();
  if (!response.ok) throw new Error(`WebDriver: ${value?.error}: ${value?.message}`);
  return value;
}

/**
 * Evaluates an expression in the window, waiting for promises. Like the
 * DevTools driver it returns undefined if the expression throws or the page
 * is just being replaced; callers poll or check the value. The expression is
 * part of the script because the page's CSP forbids eval().
 */
const evaluateIn = (session) => async (expression) => {
  const script = `
    const done = arguments[arguments.length - 1];
    (async () => (${expression.trim().replace(/;$/, '')}))().then(done, () => done(null));
  `;
  try {
    return (await command(`${session}/execute/async`, { script, args: [] })) ?? undefined;
  } catch {
    return undefined;
  }
};

const pressCtrlIn = (session) => async (key) => {
  const value = key === 'Enter' ? ENTER_KEY : key;
  await command(`${session}/actions`, {
    actions: [
      {
        type: 'key',
        id: 'keyboard',
        actions: [
          { type: 'keyDown', value: CONTROL_KEY },
          { type: 'keyDown', value },
          { type: 'keyUp', value },
          { type: 'keyUp', value: CONTROL_KEY },
        ],
      },
    ],
  });
};

/** The id of the process running `program`: the driver does not tell. */
function findProcess(program) {
  for (const pid of readdirSync('/proc').filter((name) => /^\d+$/.test(name))) {
    try {
      if (readlinkSync(`/proc/${pid}/exe`) === program) return Number(pid);
    } catch {
      // Ended meanwhile, or another user's process.
    }
  }
  return null;
}

/** False once the process ended, also while nobody has collected it yet. */
function isRunning(pid) {
  try {
    return !/^State:\s+[ZX]/m.test(readFileSync(`/proc/${pid}/status`, 'utf8'));
  } catch {
    return false;
  }
}

function kill(pid) {
  try {
    process.kill(pid, 'SIGKILL');
  } catch {
    // Already gone.
  }
}
