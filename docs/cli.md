# Command line runner

[Deutsch](de/cli.md)

`clidog` runs the requests of a collection one after another – all of
them, a folder or one request – with an environment, and reports what
happened. It is meant for CI pipelines and scripts.

## Download

**With the app:** the installers for Windows and the `.deb` bring `clidog`
along. Open a new terminal afterwards and it is there. On macOS, link it once:

```sh
sudo mkdir -p /usr/local/bin
sudo ln -s /Applications/CDog.app/Contents/MacOS/clidog /usr/local/bin/clidog
```

**Without the app,** e.g. for CI or next to the AppImage, it is a download of its
own: one program without an installer. The addresses always lead to the newest
version:

| System | File |
|---|---|
| Windows | [clidog-windows-x64.zip](https://github.com/Daedaleus/api_client/releases/latest/download/clidog-windows-x64.zip) |
| Linux (glibc 2.35 or later) | [clidog-linux-x64.tar.gz](https://github.com/Daedaleus/api_client/releases/latest/download/clidog-linux-x64.tar.gz) |
| macOS | [clidog-macos-universal.tar.gz](https://github.com/Daedaleus/api_client/releases/latest/download/clidog-macos-universal.tar.gz) |

In a pipeline on Linux:

```sh
curl -fsSL https://github.com/Daedaleus/api_client/releases/latest/download/clidog-linux-x64.tar.gz | tar -xz
./clidog-linux-x64/clidog run ./my-api --env Staging
```

For the same result every time, use a fixed version: replace `latest/download`
with `download/v0.8.0`. macOS blocks a program downloaded with the browser;
downloaded with `curl` as above it runs. From source:
`cargo build --release -p cdog_cli`.

## Running requests

```sh
clidog run ./my-api --env Staging
clidog run ./my-api --env Staging --only Auth/Login
clidog run ./my-api --env Staging --format junit > report.xml
clidog run ./my-api --env Staging --data users.csv --delay 200 --bail
```

| Option | Meaning |
|---|---|
| `--env <name>` | The environment to use, by its name. One that belongs to another has the full name `DEV/Customer`; the short one is enough if only one has it. |
| `--only <path>` | Only the folder or request at this path of names, e.g. `Auth` or `Auth/Login`. |
| `--format text\|json\|junit` | Text for people (default), JSON for programs, JUnit XML for CI systems. Everything goes to standard output. |
| `--allow-error-status` | A status of 400 or more does not count as failed. |
| `--check-schema` | Fail responses that differ from the OpenAPI description the collection was imported from ([what is checked](manual/import-export.md#checking-responses)). |
| `--data <file>` | A data file (`.csv` or `.json`): one iteration per row, its columns as variables. |
| `--iterations <n>`, `-n` | How often to run the requests; by default once per data row (at least once). With more iterations than rows the last row is used again. |
| `--delay <ms>` | Pause between two requests, in milliseconds. |
| `--bail` | Stop after the first request that failed. |

Requests run in the order of the collection tree, each exactly as the app
would send it: variables of every level, inherited auth, certificate check.
A request that cannot be sent (an unknown variable, a missing file) is
reported as failed and the run goes on.

**Data files** give each iteration its own variables, as in Postman's and
Bruno's runners:

- CSV: the first line names the variables, every further line is one
  iteration. Fields in double quotes may contain commas, line breaks and
  doubled quotes (`""`).
- JSON: an array of objects, e.g. `[{"user": "alice"}, {"user": "bob"}]`.
  Numbers and other values are used as their JSON text.

A data variable wins over the collection's, the environment's, the folders'
and the request's own variable of the same name; variables set by scripts
still win over it. With several iterations the text report shows a heading
per iteration and JUnit names end in `[2]`, `[3]` …; JSON has an
`iteration` per result.

**Exit code:** `0` when every request passed, `1` when one failed (no
response, or a status of 400 or more), `2` when the run could not start
(no collection there, unknown environment, nothing matches `--only`).

**Secrets** are decrypted with the user's own key (the same as the desktop
app's). In CI, put the content of an age key file into the environment
variable `CDOG_IDENTITY` and add its public key to the collection's
recipients ([ADR S4](adr/s4-age-keys.md)). Before 0.6 the variable was called
`API_CLIENT_IDENTITY` and the program `api-client-cli`; the variable still works
under that name.

**OAuth 2:** client credentials work as in the app. The authorization code
opens the browser for signing in, so it is meant for runs on a developer's
machine, not for CI.

**Language:** texts follow `LC_ALL`, `LC_MESSAGES` or `LANG` (German or
English); JSON and JUnit are the same in every language, apart from error
messages.

**Scripts and tests** run as in the app ([scripting](scripting.md)):
variables a script sets carry over to the following requests of the run. A
request passes only when it got a response (below 400 unless
`--allow-error-status`), its script after the response did not fail and all
its tests passed. The text report lists each test under its request, JSON
has them per result, and JUnit has one test case per request plus one per
test.

## Flows

`clidog flows` runs the [flows](scripting.md#flows) of a collection,
its tests over several requests:

```sh
clidog flows ./my-api --env Staging
clidog flows ./my-api --env Staging --only order --format junit > report.xml
```

| Option | Meaning |
|---|---|
| `--env <name>` | The environment to use, by its name. One that belongs to another has the full name `DEV/Customer`; the short one is enough if only one has it. |
| `--only <name>` | Only this flow, e.g. `order` for `flows/order.flow.ts`. |
| `--retries <n>` | Run a failing test again, up to `n` times (0 to 10). A test's own `retries` win. |
| `--format text\|json\|junit` | As above. JUnit has one suite per flow and one test case per test. |

The text report shows what happened in a test – steps, requests, checks and log
lines, in order – only if it failed; the JSON report always has it (`timeline`).
Exit code: `0` when every test passed, `1` when a test failed or a flow broke
off, `2` when the flows could not start (no collection, unknown environment,
no flow to run).

## Access of roles

`clidog access` checks that every role still gets the statuses recorded when
[comparing roles](manual/collections.md#comparing-roles) in the app:

```sh
clidog access ./my-api
clidog access ./my-api --env DEV/Guest --only Orders --format junit > report.xml
```

| Option | Meaning |
|---|---|
| `--env <name>` | Only this environment; may be given several times. By default all with recorded statuses. |
| `--only <path>` | Only this folder or request, by its names, e.g. `Orders/List`. |
| `--delay <ms>` | Pause between two requests. |
| `--format text\|json\|junit` | As above. JUnit has one test case per role and request. |

Only requests with a recorded status are sent, whatever their method, after
the login chosen in the app. Exit code: `0` when every status is as expected,
`1` when one differs, a login failed or a server did not answer, `2` when the
check could not start (no collection, unknown environment, nothing recorded).
