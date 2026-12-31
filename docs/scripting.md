# Scripts

[Deutsch](de/scripting.md)

<!-- {% raw %} -->

Every request can have two scripts, in TypeScript or plain JavaScript:

- **Before the request** – runs before `{{variables}}` are filled in. It can
  change method, URL, headers and a JSON or text body, and set variables.
- **After the response** – runs once the response has arrived. It can read
  the response and set variables, e.g. a token for the following requests.

Scripts are edited in the request's *Scripts* section and saved in the
request file ([format](format/v1.md#scripts)). What they log appears in the
*Log* tab of the response.

The collection and every folder can have the same two scripts (click
it in the tree, section *Scripts*), e.g. a
login or a common header for all requests in it. Before sending they run
from the outside in – collection, outer folders, inner folders, then the
request's own script – and after the response in reverse order. Each sees
what the ones before changed and set; one that fails stops the rest, and
its error names the folder or collection. The command line runner runs
them too.

```ts
// Before the request
req.setHeader('X-Request-Id', String(Date.now()));
if (!env.has('token')) log('no token yet – log in first');

// After the response
const body = res.json<{ token: string }>();
env.set('token', body.token);
log('logged in, status', res.status);
```

## API

The complete API with all types is
[`shared-api.d.ts`](https://github.com/Daedaleus/api_client/blob/main/crates/cdog_scripting/api/shared-api.d.ts) and
[`script-api.d.ts`](https://github.com/Daedaleus/api_client/blob/main/crates/cdog_scripting/api/script-api.d.ts).

| Name | What |
|---|---|
| `req` | The request: `method`, `url`, `body` (JSON or text, else `null`), `getHeader`, `setHeader`, `removeHeader`, `headers()`. Before sending changes take effect; afterwards it is the request as sent. |
| `res` | The response (only after it): `status`, `timeMs`, `getHeader`, `headers()`, `text()`, `json()`, `xml()` ([XML](#xml-and-soap)). |
| `env` | Variables: `get`, `has` see every variable that applies to the request; `set` sets one. |
| `cdog` | Time and random values as in [`{{$now}}`](manual/environments.md#dynamic-values): `now('+2h utc')`, `today("-1d 'dd.MM.yyyy'")`, `uuid()`, `randomInt(1, 6)`, `randomString(8)`, `randomEmail()`. |
| `log(...)` / `console.log(...)` | A line in the log; values other than strings as JSON. |
| `test(name, check)` | A named test; see below. |
| `expect(value)` | Checks inside a test, e.g. `expect(res.status).toBe(200)`. |

**Variables set with `env.set`** are the strongest of all – stronger than
the request's own – and apply to this and the following requests of the
collection until it is closed. They are kept in memory only and never
written to disk, so a token a script stores cannot end up in git.

## XML and SOAP

`res.xml()` reads an XML answer and returns its root element:

```ts
const order = res.xml().find('/Envelope/Body/PlaceOrderResponse');
test('has a price', () => expect(order?.find('price')?.text).toBe('4.20'));
env.set('orderId', order?.attribute('id') ?? '');
log(res.xml().findAll('//item').length, 'items');
```

- An element has `name`, `text`, `children`, `attribute(name)`, `find(path)` and
  `findAll(path)`. Values are always text; use `Number(…)` to calculate.
- Paths leave out the namespace prefix: `Body` finds `soap:Body`. They start at the
  element, or at the top of the document with a slash (`/Envelope/Body`).
  `//item` finds it anywhere, `item[2]` is the second one, `*` any.
- The editor suggests the paths and attributes of the last response in `find('…')`,
  `findAll('…')` and `attribute('…')`, or those of the saved examples; in a flow those
  of its last run.
- XML with a document type (`<!DOCTYPE …>`) is not read.

## Tests

```ts
test('status is 200', () => {
  expect(res.status).toBe(200);
});

test('returns the product', () => {
  const product = res.json();
  expect(product).toHaveProperty('id', 42);
  expect(product.tags).toContain('tea');
  expect(res.getHeader('content-type')).toMatch(/json/);
});
```

A failing `expect` fails only its test; the script goes on. Results appear
in the response's *Tests* tab (passed of total, with the reason for each
failure). Tests may be `async`. `expect` outside a test fails the whole
script.

Checks: `toBe`, `toEqual` (deep), `toBeTruthy`, `toBeFalsy`, `toBeDefined`,
`toBeUndefined`, `toBeNull`, `toBeGreaterThan`, `toBeGreaterThanOrEqual`,
`toBeLessThan`, `toBeLessThanOrEqual`, `toContain`, `toMatch`,
`toHaveLength`, `toHaveProperty`; each one can be turned around with `.not`
(`expect(res.status).not.toBe(500)`).

The [command line runner](cli.md) runs the tests too: a request passes only
when all its tests pass, and the JUnit report lists every test.

## Scripts from Postman and Bruno

Imported collections keep their scripts as they are: Postman's pre-request
and test scripts (and Insomnia's) become the scripts before the request and after the
response, Bruno's `script:pre-request`, `script:post-response` and `tests`
likewise. Bruno's declarative `assert` block becomes tests
(`res.status: eq 200` → `test(…, () => expect(res.getStatus()).to.eql(200))`);
assertions without a counterpart are listed after the import.

So that these scripts run unchanged, the API also offers the commonly used
part of both tools
([`compat.d.ts`](https://github.com/Daedaleus/api_client/blob/main/crates/cdog_scripting/api/compat.d.ts)):

- **Chai-style assertions** – `expect(x).to.equal(1)`, `.to.be.above(2)`,
  `.to.have.property('id')`, `.to.include('a')`, `.to.be.a('string')`,
  `.not`, `.deep` and more; also `pm.expect`.
- **Postman** – `pm.test`, `pm.expect`, `pm.response` (`code`, `json()`,
  `text()`, `responseTime`, `headers.get()`, `to.have.status(200)`,
  `to.have.header(…)`, `to.be.ok`), `pm.request` (method, URL, headers,
  body), `pm.environment` / `pm.variables` / `pm.collectionVariables` /
  `pm.globals` (`get`, `set`, `unset`, `has`, `replaceIn`).
- **Insomnia** – `insomnia` is the same object as `pm`
  (`insomnia.test`, `insomnia.expect`, `insomnia.response` …).
- **Bruno** – `bru.getEnvVar` / `setEnvVar` / `getVar` / `setVar` /
  `interpolate`, `req.getUrl()` / `setUrl()` / `getMethod()` /
  `setBody()` …, `res.getStatus()` / `getBody()` / `getHeader()` /
  `getResponseTime()` and `res.body`.

All variable scopes of Postman and Bruno are the script variables here
(`env`): what a script sets applies to the following requests of the
collection and is never saved. Sending further requests from a script
(`pm.sendRequest`, `bru.sendRequest`), changing the run order
(`setNextRequest`) and waiting (`bru.sleep`) are not supported and stop
the script with a clear error.

## Limits

Scripts run in a sandbox ([ADR S1](adr/s1-script-runtime.md)): a fresh
JavaScript engine (QuickJS) per run, stopped after **5 seconds** or **64 MB**
of memory. There is nothing but the API above – no `fetch`, timers, files,
`require` or Node.js modules, no `Intl`.

A script that fails stops what follows: a broken script **before** the
request means the request is not sent; one **after** the response leaves
the response visible with the error above it. The command line runner
counts a failing script after the response as a failed request.

TypeScript types are removed before running, not checked. Syntax errors and
errors while running are reported with the line of the script as written,
e.g. `TypeError: cannot read property 'length' of undefined (line 9)`. The
editor checks types and completes the API while you type
([ADR S2](adr/s2-script-assist.md)).

## Flows

A flow tests several requests together, e.g. sign in, create an order, delete
it again. It is a file in the collection's `flows` folder, e.g.
`flows/order.flow.ts`:

```ts
test('creates and deletes an order', async () => {
  await step('signs in', async () => {
    const login = await send('Auth/Login', { variables: { user: 'alice' } });
    env.set('token', login.json<{ token: string }>().token);
  });

  const order = await send('Orders/Create', { body: { item: 1 } });
  expect(order.status).toBe(201);

  env.set('orderId', order.json<{ id: number }>().id);
  expect((await send('Orders/Delete')).status).toBe(204);
});
```

```ts
test.each(dataFile('users.csv'))('signs in $name', { retries: 1 }, async (user) => {
  const login = await send('Auth/Login', { variables: { user: user.name } });
  expect(login.status).toBe(200);
});
```

- `test(name, run)` adds a test. The tests of a file run one after another; a
  failing one does not stop the next. A flow needs at least one.
- `send(path, overrides?)` sends a saved request of the collection and returns
  its response, with the same members as `res`. The path names folders and
  request; the first in the tree is taken if several have the same path. A
  flow cannot send to a URL of its own – only requests of the collection.
- `overrides` change the request for this sending only: `variables` (stronger
  than all others), `headers` (replace those of the same name) and `body`
  (text, or a value sent as JSON).
- `test.each(rows)(name, run)` adds one test per row and passes the row to
  `run`. In the name, `$column` stands for a value of the row and `%s` for the
  whole row.
- `dataFile(name)` reads the rows of a CSV or JSON file from the `flows` folder,
  in the same format as the [runner's data files](cli.md). Paths to other
  folders are refused. All values are text.
- `test(name, { retries: 2 }, run)` runs a failing test again, up to 10 times;
  the last attempt decides. Variables set by a failed attempt stay set.
- `step(name, run)` groups a part of a test under a name in the results and
  returns what `run` returns. Steps can be nested.
- An error status such as 404 is a normal response – check it with `expect`.
  `send` throws if the request does not exist, cannot be sent, or one of its
  scripts fails.
- The request's own scripts run as always. Their `test(…)` results do not
  decide whether the flow passes.
- `env`, `cdog`, `log`, `console` and `expect` work as in scripts. Variables set with
  `env.set` are shared with the scripts of the requests and the following
  flows.
- `req`, `res` and the `pm`/`bru` compatibility do not exist in flows.
- A flow file may take 5 minutes and use 64 MB of memory.

The exact types are in
[`flow-api.d.ts`](https://github.com/Daedaleus/api_client/blob/main/crates/cdog_scripting/api/flow-api.d.ts). Flows run in
the app (*Flows* in the navigation) and on the
[command line](cli.md#flows).

<!-- {% endraw %} -->
