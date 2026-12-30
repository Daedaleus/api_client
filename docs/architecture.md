# Architecture

<!-- {% raw %} -->

Status: describes the code as of v0.8.0 (milestones M1–M6 are done).
Decisions with lasting impact are recorded as ADRs in [`docs/adr/`](https://github.com/Daedaleus/api_client/tree/main/docs/adr).

## Goals

- **Replaceable user interface.** Everything below the UI is UI-agnostic; a
  second UI (e.g. egui instead of Tauri) must not require changes below the
  application layer.
- **Testable core.** Domain logic is pure; I/O sits behind traits (ports)
  with fakes for tests.
- **Small start (YAGNI).** Crates appear with the milestone that needs them.

## Workspace and dependency direction

Local crates are called after the product, `cdog_…`; the command line program
is `clidog`. Before 0.6 both had other names: `cdog_domain::product` knows the
former ones, so that files, folders and variables from then still work.

```
       apps/desktop (cdog_desktop, Tauri)   crates/cdog_cli   [egui, fallback]
                          \                        |                   /
                           +---- composition roots: wire adapters into cdog_app ----+
                                       |                     |
   adapters:   cdog_storage   cdog_http   cdog_secrets   cdog_scripting   cdog_interchange
                    \          |          |             |              /
                     +-------- implement the ports defined in --------+
                                        cdog_app   use cases, commands/queries/events,
                                          |      view models, ports (traits)
                                        cdog_domain  pure: types, rules, interpolation
```

- Dependencies point **inwards only**. `cdog_domain` has no internal
  dependencies, no I/O and no async. `cdog_app` depends only on `cdog_domain`.
- Adapters depend on `cdog_app`/`cdog_domain`, never on each other or on a UI.
- Only composition roots (`apps/desktop`, `crates/cdog_cli`) know the adapters.
- Test doubles for the ports (`FakeHttpSender`, `MemoryStore`, …) live
  in `cdog_app::testing`, compiled for `cdog_app`'s own tests and for other
  crates via the `testing` feature. A separate test-util crate would see a
  different copy of the port traits in `cdog_app`'s unit tests.

| Crate | Milestone | Responsibility |
|---|---|---|
| `cdog_domain` | M0 | Collection, folder, request, environment, variable, response, protocol types, `{{var}}` resolution |
| `cdog_app` | M1 | Facade, use cases, ports, view models, events |
| `cdog_http` | M1 | `HttpSender` adapter (reqwest), one shared client |
| `cdog_desktop` | M1 | Tauri app: thin commands, event forwarding |
| `cdog_storage` | M2 | File format, migrations, backups |
| `cdog_secrets` | M3 | age encryption, recipients, key store |
| `cdog_scripting` | M4 | JavaScript engine, TypeScript transpiling, sandbox, checker and completion |
| `cdog_interchange` | M6 | Import (Postman, Insomnia, Bruno, OpenAPI, WSDL, HAR, cURL), export (Postman, cURL, code snippets, Playwright), data files |
| `cdog_cli` | M6 | Command line runner for CI |

## Application layer (`cdog_app`)

An `App` facade built from `Ports`:

- `execute(Command) -> Result<CommandAck, AppError>` – changes state.
- `query(Query) -> Result<QueryResult, AppError>` – reads state.
- `subscribe() -> Receiver<AppEvent>` – results of long work (sending,
  scripts) arrive as events; commands return a `RunId` immediately.

**Open collections:** the app keeps only which collections are open (id and
folder). Every collection command reads the collection anew from the store,
acts on the files the store reports and answers with the tree as it is
afterwards – so changes made outside the app (an editor, `git pull`) show up
without a watcher, and there is no cache to get out of step.

Ports (traits) live in `cdog_app::ports`; their test doubles in
`cdog_app::testing`:

| Port | Adapter | Purpose |
|---|---|---|
| `HttpSender` | `cdog_http` | Send a request, open a WebSocket connection |
| `BrowserLogin` | `cdog_http` | OAuth 2 sign-in in the browser |
| `CollectionStore` | `cdog_storage` | Collections, environments, flows on disk |
| `HistoryStore` | `cdog_storage` | Request history |
| `SettingsStore` | `cdog_storage` | Settings of the app |
| `CookieStore` | `cdog_storage` | Cookie jars between two starts (already encrypted by `cdog_app`) |
| `SecretVault` | `cdog_secrets` | Encrypt and decrypt secrets, own key |
| `ScriptRunner` | `cdog_scripting` | Run scripts and flows (a flow sends through `FlowHost`, implemented by `cdog_app`) |
| `ScriptAssist` | `cdog_scripting` | Diagnostics and completion |

View models are plain serde structs. Display texts travel as
`UserText { key, args }` and are translated only in the UI, so a language
switch also covers messages that are already shown.

## Desktop UI (Tauri)

- `apps/desktop/src-tauri` (`cdog_desktop`): `main.rs` only starts; each Tauri
  command is a thin call into `cdog_app`; events are forwarded to the window.
  Tauri's tokio runtime is the single background runtime.
- `apps/desktop/src`: Svelte 5 + Vite + TypeScript (strict), components by
  Atomic Design, BEM CSS, design tokens for light/dark, CodeMirror 6 as
  editor for scripts, flows and bodies.
- UI state lives in plain classes with Svelte runes in `src/lib/workspace/`:
  `TabsState` (editor tabs, routing run results to the tab that started the
  run), `CollectionsState` (open trees, remembered for the next start),
  `Dialogs` (questions to the user, awaited as promises) and `Workspace`
  (actions that touch several of them). Components only render and call
  them; tests drive them through a fake `Api`.
- **Typed boundary:** `tauri-specta` generates `src/lib/bindings.ts` from the
  Rust types (behind an optional `specta` feature in `cdog_app`). The program
  `cdog_desktop --bin bindings` writes it (`mise run bindings`) or checks it
  (`--check`, part of `mise run lint` and CI). A program, not a unit test:
  test binaries linking Tauri cannot start on Windows (missing application
  manifest), so `cdog_desktop` has no unit tests – its logic lives in
  `cdog_app`. The UI imports the types through `src/lib/types.ts`.
- Large response bodies: metadata plus a preview in the view model, the raw
  body via a binary IPC response – never one huge JSON string.
- **egui fallback:** `apps/egui` would build the same `App` with the same
  adapters and drain `AppEvent`s each frame.

## Domain model (sketch)

- IDs as newtypes over UUIDv7 (`CollectionId`, `ItemId`, `EnvironmentId`),
  stored in the files so they survive renames.
- `Request`: `HttpMethod`, URL template, params, headers (with `enabled`),
  `Body` (none, JSON, text, form, multipart, GraphQL, binary file reference), `Auth`
  (inherit, none, Basic, Bearer, API key, Digest, AWS Signature v4, OAuth 2), scripts (pre-request,
  post-response, tests), settings.
- `Variable` value is `Plain(String)` or `Secret(SecretRef)`; secret values
  are zeroized in memory and masked in `Debug`/`Display`.
- Variable precedence: runtime > request > folder > environment (one that
  belongs to another wins over it, `environment_tree`) > collection
  (`cdog_domain::scope`; runtime variables are set by scripts).
- A failed request is a normal outcome (`RunOutcome::Failed`), not an error
  that crashes anything.

## File format

TOML, one file per request, comments and order preserved on save
(`toml_edit`). Every file carries `version`; loading migrates in memory, files
are rewritten only when the user saves, atomically (temporary file, then
rename). Damaged files are reported, skipped and never overwritten; files from
a newer version open read-only. Specification: [`docs/format/v1.md`](format/v1.md);
implementation: `cdog_storage`.

```
my-api/
  collection.toml        # format, version, defaults, secrets policy
  .age-recipients        # public keys (age1…, ssh-ed25519 …)
  environments/dev.toml  # variables; secrets only as a marker
  secrets/dev.age        # age-encrypted values
  users/folder.toml      # folder settings and item order
  users/get-user.toml    # one request
```

## Spikes before the big decisions

Time-boxed (2–3 days) in `spikes/<topic>` on a `spike/<topic>` branch; the
result is an ADR, spike code is never merged into the crates.

1. **S1 Script runtime:** an embedded JavaScript engine for TypeScript
   scripts – QuickJS (`rquickjs`) vs. Boa vs. V8 (`deno_core`), with type
   stripping by `oxc` or `swc`: size, start time, timeouts, sandbox,
   language coverage, distribution. Decided: QuickJS with oxc –
   [`docs/adr/s1-script-runtime.md`](adr/s1-script-runtime.md).
2. **S2 Checker and completion:** the TypeScript language service (in the
   web view, or in the script engine behind a port) vs. own checks from the
   `.d.ts` declarations in Rust (e.g. `oxc` parser and semantic analysis).
   Decided: the language service in QuickJS –
   [`docs/adr/s2-script-assist.md`](adr/s2-script-assist.md).
3. **S3 Tauri reality check:** Linux WebKitGTK, large responses, bundling –
   go/no-go for Tauri vs. egui. Proposed: stay with Tauri; Linux and macOS
   still to be confirmed at runtime – [`docs/adr/s3-tauri.md`](adr/s3-tauri.md).
4. **S4 age keys (ADR):** identity location, SSH keys as recipients,
   re-encryption on recipient changes, CI identity – decided:
   [`docs/adr/s4-age-keys.md`](adr/s4-age-keys.md).

## Milestones

All done; further work is tracked as
[GitHub issues](https://github.com/Daedaleus/api_client/issues).

- **M0** Repository foundation: hooks, CI, templates, scripts, workspace.
- **M1** Walking skeleton: send a request from the Tauri UI end to end.
- **M2** Collections on disk.
- **M3** Environments, interpolation, secrets with age.
- **M4** TypeScript scripting with checker and completion.
- **M5** Bodies and auth.
- **M6** Import/export and command line runner.

<!-- {% endraw %} -->
