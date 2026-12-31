// --- Runtime: sends a request the way the API client does --------------------
// `{{variables}}` (weakest first: collection, environment, folders, request;
// set by scripts strongest), path variables, auth, scripts with the client's
// script API (req, res, env, log, test, expect).

/** Folder that relative file paths of bodies are read from. */
const COLLECTION_DIR = process.env.COLLECTION_DIR ?? '.';
/** A status of 400 or above fails the test, as in the client's runner. */
const ALLOW_ERROR_STATUS = false;

type Layer = Record<string, string>;
type Body =
  | { kind: 'none' }
  | { kind: 'text'; text: string; contentType: string }
  | { kind: 'form'; fields: [string, string][] }
  | { kind: 'multipart'; fields: [string, string, boolean][] }
  | { kind: 'file'; path: string }
  | { kind: 'graphql'; query: string; variables: string; operation: string };
type Auth =
  | { kind: 'none' }
  | { kind: 'basic'; username: string; password: string }
  | { kind: 'bearer'; token: string }
  | { kind: 'apiKey'; name: string; value: string; inQuery: boolean };
// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Script = (api: any) => unknown;
interface Scope {
  variables: Layer;
  before: Script | null;
  after: Script | null;
}
interface Call {
  method: string;
  url: string;
  pathParams: [string, string][];
  headers: [string, string][];
  body: Body;
  auth: Auth;
  scopes: Scope[];
  followRedirects: boolean;
  ignoreHTTPSErrors: boolean;
  timeoutMs: number;
}

/** Variables set by scripts: kept for the later requests of this file. */
const scriptVariables: Layer = {};

function fill(text: string, values: Layer): string {
  return text.replace(/\{\{\s*([^{}]+?)\s*\}\}/g, (whole, name: string) => values[name] ?? dynamicValue(name) ?? whole);
}

/** `cdog` of scripts: time and random values. */
const cdog = {
  now: (how = '') => made('$now', how),
  today: (how = '') => made('$today', how),
  uuid: () => made('$uuid'),
  randomInt: (min = 0, max = 1000) => Number(made('$randomInt', min, max)),
  randomString: (length = 16) => made('$randomString', length),
  randomEmail: () => made('$randomEmail'),
};

function made(...parts: unknown[]): string {
  const name = parts.join(' ').trim();
  const value = dynamicValue(name);
  if (value === undefined) throw new TypeError(`"${name}" is not a dynamic value`);
  return value;
}

function fillPath(url: string, params: [string, string][], values: Layer): string {
  const end = url.search(/[?#]/);
  const path = end < 0 ? url : url.slice(0, end);
  const rest = end < 0 ? '' : url.slice(end);
  const known = new Map(params);
  const filled = path.replace(/\/:([A-Za-z0-9_-]+)/g, (whole, name: string) =>
    known.has(name) ? `/${fill(known.get(name)!, values)}` : whole,
  );
  return filled + rest;
}

function text(value: unknown): string {
  return typeof value === 'string' ? value : JSON.stringify(value);
}

function log(...items: unknown[]): void {
  console.log(items.map(text).join(' '));
}

/** `env` of scripts: what they set is stronger than `defined`. */
function scriptEnv(defined: () => Layer) {
  const values = (): Layer => ({ ...defined(), ...scriptVariables });
  return {
    get: (name: string): string | undefined => values()[name],
    has: (name: string) => name in values(),
    set: (name: string, value: string | number | boolean) => {
      scriptVariables[name] = String(value);
    },
  };
}

/**
 * Sends `call` with its scripts; `strongest` are variables that win over all
 * others. Returns the response and which tests of the scripts failed.
 */
async function perform(request: APIRequestContext, call: Call, strongest: Layer = {}) {
  const defined = (): Layer => Object.assign({}, ...call.scopes.map((scope) => scope.variables));
  const values = (): Layer => ({ ...defined(), ...scriptVariables, ...strongest });
  const env = scriptEnv(defined);
  const failures: string[] = [];
  const check = (name: string, run: () => unknown) => {
    try {
      run();
    } catch (error) {
      failures.push(`${name}: ${error instanceof Error ? error.message : String(error)}`);
    }
  };
  const headers = new Map<string, [string, string]>();
  for (const [name, value] of call.headers) headers.set(name.toLowerCase(), [name, value]);
  const req = {
    method: call.method,
    url: call.url,
    body: call.body.kind === 'text' ? call.body.text : null,
    getHeader: (name: string) => headers.get(name.toLowerCase())?.[1],
    setHeader: (name: string, value: string) => void headers.set(name.toLowerCase(), [name, value]),
    removeHeader: (name: string) => void headers.delete(name.toLowerCase()),
    headers: () => Object.fromEntries([...headers.values()]),
  };
  const api = { req, env, cdog, log, console: { ...console, log }, test: check, expect };

  for (const scope of call.scopes) await scope.before?.(api);

  const now = values();
  const url = new URL(fill(fillPath(req.url, call.pathParams, now), now));
  const sent: Record<string, string> = {};
  for (const [name, value] of headers.values()) sent[name] = fill(value, now);
  const auth = call.auth;
  if (auth.kind === 'basic') {
    const user = `${fill(auth.username, now)}:${fill(auth.password, now)}`;
    sent['Authorization'] = `Basic ${Buffer.from(user).toString('base64')}`;
  } else if (auth.kind === 'bearer') {
    sent['Authorization'] = `Bearer ${fill(auth.token, now)}`;
  } else if (auth.kind === 'apiKey' && auth.inQuery) {
    url.searchParams.append(fill(auth.name, now), fill(auth.value, now));
  } else if (auth.kind === 'apiKey') {
    sent[fill(auth.name, now)] = fill(auth.value, now);
  }
  const read = (file: string) => fs.readFileSync(path.resolve(COLLECTION_DIR, fill(file, now)));
  const body = call.body;
  const options: Parameters<APIRequestContext['fetch']>[1] = {
    method: req.method,
    headers: sent,
    maxRedirects: call.followRedirects ? undefined : 0,
    ignoreHTTPSErrors: call.ignoreHTTPSErrors,
    timeout: call.timeoutMs,
  };
  const defaultType = (contentType: string) => {
    const hasType = Object.keys(sent).some((name) => name.toLowerCase() === 'content-type');
    if (!hasType) sent['Content-Type'] = contentType;
  };
  if (body.kind === 'text') {
    defaultType(body.contentType);
    // As bytes: Playwright would encode a text that is not valid JSON again.
    options.data = Buffer.from(fill(req.body ?? '', now));
  } else if (body.kind === 'form') {
    options.form = Object.fromEntries(body.fields.map(([name, value]) => [name, fill(value, now)]));
  } else if (body.kind === 'multipart') {
    options.multipart = Object.fromEntries(
      body.fields.map(([name, value, isFile]) => [
        name,
        isFile
          ? { name: path.basename(value), mimeType: 'application/octet-stream', buffer: read(value) }
          : fill(value, now),
      ]),
    );
  } else if (body.kind === 'file') {
    options.data = read(body.path);
  } else if (body.kind === 'graphql') {
    defaultType('application/json');
    const variables = fill(body.variables, now).trim();
    options.data = Buffer.from(
      JSON.stringify({
        query: fill(body.query, now),
        operationName: fill(body.operation, now).trim() || undefined,
        variables: variables ? JSON.parse(variables) : undefined,
      }),
    );
  }

  const started = Date.now();
  const response = await request.fetch(url.toString(), options);
  const received = await response.body();
  const timeMs = Date.now() - started;
  const res = {
    status: response.status(),
    timeMs,
    getHeader: (name: string) => response.headers()[name.toLowerCase()],
    headers: () => response.headers(),
    text: () => received.toString('utf8'),
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    json: <T = any>(): T => JSON.parse(received.toString('utf8')) as T,
    // Defined at the end of the file if it is used.
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    xml: (): any => (globalThis as any).__parseXml(received.toString('utf8')),
  };
  for (const scope of [...call.scopes].reverse()) await scope.after?.({ ...api, res });
  return { res, failures };
}

/** The test of a request: sends it; its status and scripts decide. */
async function send(request: APIRequestContext, call: Call): Promise<void> {
  const { res, failures } = await perform(request, call);
  if (!ALLOW_ERROR_STATUS) expect(res.status, 'status').toBeLessThan(400);
  expect(failures, 'failed script tests').toEqual([]);
}
