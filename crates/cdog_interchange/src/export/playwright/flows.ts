
// --- Runtime of the flows: tests that send several of the requests -----------

/** The requests by folder names and name, e.g. `Auth/Login`. */
const requests: Record<string, Call> = {};

interface Overrides {
  variables?: Record<string, string | number | boolean>;
  headers?: Record<string, string>;
  body?: unknown;
}
type Row = Record<string, string>;

/** The fixture of the test that runs. */
let fixture: APIRequestContext;

/** `send(path, overrides)` of a flow; its scripts' tests do not count. */
async function sendSaved(name: string, overrides: Overrides = {}) {
  const saved = requests[name];
  if (!saved) throw new Error(`no request ${JSON.stringify(name)} in this collection`);
  const call = { ...saved };
  for (const [header, value] of Object.entries(overrides.headers ?? {})) {
    const others = call.headers.filter(([other]) => other.toLowerCase() !== header.toLowerCase());
    call.headers = [...others, [header, String(value)]];
  }
  const { body } = overrides;
  if (body !== undefined) {
    call.body = {
      kind: 'text',
      text: typeof body === 'string' ? body : JSON.stringify(body),
      contentType: call.body.kind === 'text' ? call.body.contentType : 'application/json',
    };
  }
  const variables = Object.entries(overrides.variables ?? {});
  const layer = Object.fromEntries(variables.map(([key, value]) => [key, String(value)]));
  return (await perform(fixture, call, layer)).res;
}

interface TestOptions {
  retries?: number;
}
/** `(name, run)` or `(name, options, run)`. */
interface AddTest<Args extends unknown[]> {
  (name: string, run: (...args: Args) => unknown): void;
  (name: string, options: TestOptions, run: (...args: Args) => unknown): void;
}

function flowTest(name: string, ...rest: unknown[]): void {
  const run = rest.pop() as () => unknown;
  const { retries } = (rest[0] ?? {}) as TestOptions;
  const add = () =>
    test(name, async ({ request }) => {
      fixture = request;
      await run();
    });
  if (retries === undefined) {
    add();
    return;
  }
  test.describe(() => {
    test.describe.configure({ retries });
    add();
  });
}

/** One test per row; `$column` and `%s` in the name are its values. */
function flowTestEach<T>(rows: readonly T[]): AddTest<[T]> {
  return (name: string, ...rest: unknown[]) => {
    const run = rest.pop() as (row: T) => unknown;
    rows.forEach((row, index) => {
      const values = (typeof row === 'object' && row !== null ? row : {}) as Record<string, unknown>;
      const filled = name.replace(
        /%s|\$([\p{L}_][\p{L}\p{N}_]*)/gu,
        (whole, column?: string) => {
          if (column === undefined) return text(row);
          return Object.hasOwn(values, column) ? text(values[column]) : whole;
        },
      );
      flowTest(filled === name ? `${name} (${index + 1})` : filled, ...rest, () => run(row));
    });
  };
}

/** The records of a CSV text; fields in quotes may hold commas and lines. */
function csvRecords(csv: string): string[][] {
  const records: string[][] = [];
  const field = /(?:"((?:[^"]|"")*)"|([^,\r\n]*))(,|\r?\n|$)/gy;
  let record: string[] = [];
  while (field.lastIndex < csv.length) {
    const match = field.exec(csv);
    if (!match) throw new Error('not a valid CSV file');
    record.push(match[1]?.replaceAll('""', '"') ?? match[2]);
    if (match[3] === ',' && field.lastIndex < csv.length) continue;
    if (match[3] === ',') record.push('');
    if (record.length > 1 || record[0] !== '') records.push(record);
    record = [];
  }
  return records;
}

/** The rows of a CSV or JSON file in the collection's `flows` folder. */
function dataFile(name: string): Row[] {
  const content = fs.readFileSync(path.resolve(COLLECTION_DIR, 'flows', name), 'utf8');
  if (name.toLowerCase().endsWith('.json')) {
    const rows = JSON.parse(content) as Record<string, unknown>[];
    return rows.map((row) =>
      Object.fromEntries(
        Object.entries(row).map(([key, value]) => [key, value === null ? '' : text(value)]),
      ),
    );
  }
  const [header = [], ...records] = csvRecords(content.replace(/^\uFEFF/, ''));
  return records.map((record) => {
    if (record.length !== header.length) throw new Error(`${name}: a row does not fit the header`);
    return Object.fromEntries(header.map((key, index) => [key, record[index]]));
  });
}

const flowApi = {
  test: Object.assign(flowTest as AddTest<[]>, { each: flowTestEach }),
  step: <T>(name: string, run: () => T | Promise<T>): Promise<T> =>
    test.step(name, async () => run()),
  send: sendSaved,
  dataFile,
  env: scriptEnv(() => Object.assign({}, collection.variables, environment.variables)),
  log,
  console: { ...console, log },
  cdog,
  expect,
};
