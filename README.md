<div align="center">

<img src="apps/desktop/src-tauri/icons/128x128@2x.png" alt="CDog logo: a dog carrying a letter" width="128">

# CDog

**Send, test and document API requests: REST, GraphQL, SOAP, gRPC and WebSocket, with collections as plain files in git.**

[![Release](https://img.shields.io/github/v/release/Daedaleus/api_client)](https://github.com/Daedaleus/api_client/releases/latest)
[![CI](https://github.com/Daedaleus/api_client/actions/workflows/ci.yml/badge.svg)](https://github.com/Daedaleus/api_client/actions/workflows/ci.yml)
[![Audit](https://github.com/Daedaleus/api_client/actions/workflows/audit.yml/badge.svg)](https://github.com/Daedaleus/api_client/actions/workflows/audit.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

[Download](https://github.com/Daedaleus/api_client/releases/latest) ·
[Quick start](#quick-start) ·
[Manual](https://daedaleus.github.io/api_client/manual/) ·
[Handbuch (Deutsch)](https://daedaleus.github.io/api_client/de/manual/) ·
[Report a bug](https://github.com/Daedaleus/api_client/issues)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/request-dark.webp">
  <img src="docs/images/request-light.webp" alt="A POST request with a JSON body, its response with status 201 and two passed tests">
</picture>

A fast desktop app for Windows, Linux and macOS, written in Rust – an
alternative to tools like Bruno or Postman. **No premium tier, no account, no
cloud:** every feature is available to everyone.

CDog is short for *Courierdog*. The app is still in
early development, but usable.

## Features

- **Collections as plain files:** one readable TOML file per request, made to be
  versioned in git next to your code
- **Projects** group collections; the file goes into git, so the whole team opens the
  same ones
- **REST, GraphQL, SOAP, gRPC, WebSocket and SignalR**, with the gRPC schema from
  `.proto` files or from the server and SOAP requests from the WSDL
- **Authentication:** Basic, Bearer, API key, Digest, AWS Signature v4, OAuth 2
  and client certificates
- **Compare roles:** send the same requests as several users and see who may do
  what; record it and check it in CI
- **Try values:** send a request with a range of ids or a list of values and see which
  answers stand out
- **Checks responses against the OpenAPI description:** missing fields, wrong types and
  fields nobody documented, without a script
- **Variables and environments:** `{{variable}}` in every field, all environments
  side by side in a table, a colour for each, e.g. red for production, and
  sub-environments, e.g. the roles *Customer* and *Admin* of `DEV`
- **Built-in values** for the current time (shifted, in any time zone and format), UUIDs
  and random data
- **Encrypted secrets**, shared safely through git with your team and CI, for age and
  SSH keys
  ([how it works](https://daedaleus.github.io/api_client/manual/secrets.html))
- **Scripts and tests in TypeScript**, sandboxed, with type checking and
  completion in the editor, for JSON and XML responses
- **Flows:** tests over several requests, with steps, data sets, retries and a
  timeline
- **Runs whole collections**, in the app or on the command line with JUnit and
  JSON reports
- **Response viewer** with search, JSONPath filter, saved examples and a history;
  click a value to test it or keep it as a variable
- **Imports** Postman, Insomnia, Bruno, OpenAPI, WSDL (SOAP), HAR and cURL
- **Follows the API:** an imported collection is updated from its OpenAPI or
  WSDL description, with a preview of every change; your auth, variables and scripts stay
- **Exports** to Postman, cURL, Playwright tests and code (JavaScript, Python, Go,
  HTTPie)
- **Works without telemetry**, in English and German, in light and dark

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/flow-dark.webp">
  <img src="docs/images/flow-light.webp" alt="A flow that signs in, orders tea and cancels the order, with the timeline of its run">
</picture>

<details>
<summary>More pictures: environments, runs and SOAP</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/environments-dark.webp">
  <img src="docs/images/environments-light.webp" alt="All environments of a collection side by side in a table">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/runs-dark.webp">
  <img src="docs/images/runs-light.webp" alt="A run of the whole collection with the tests of one request">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/soap-dark.webp">
  <img src="docs/images/soap-light.webp" alt="A SOAP request; a value of its XML response can be tested or kept as a variable">
</picture>

</details>

## Installation

Download the file for your system from the
[latest release](https://github.com/Daedaleus/api_client/releases/latest).

| System | File | Note |
|---|---|---|
| Windows | `…-setup.exe` (for you alone) or `….msi` (for all users of the computer) | Not code-signed. If SmartScreen warns: *More info* > *Run anyway* |
| Linux | `….AppImage` or `….deb` | Make the AppImage executable with `chmod +x`; the `.deb` is for Debian and Ubuntu |
| macOS 13.3 or later | `….dmg` | Apple Silicon and Intel. Not signed by a registered developer: allow the first start under *System Settings* > *Privacy & Security* > *Open Anyway* |

<details>
<summary>Verify the download</summary>

Every release has checksums (`SHA256SUMS.txt`) and a signed build provenance
attestation. With the [GitHub CLI](https://cli.github.com):

```
gh attestation verify <file> --repo Daedaleus/api_client
```

</details>

The [command line runner](https://daedaleus.github.io/api_client/cli.html) `clidog` comes with the installers and the
`.deb`; open a new terminal and it is there. For CI it is also a download of its
own: `clidog-….zip` for Windows, `….tar.gz` for Linux and macOS. To build it or
the app yourself, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Quick start

1. **Send a request:** enter a URL and press *Send* or `Ctrl+Enter`. Headers, body
   and authentication are in the tabs below the URL.
2. **Create or import a collection** with *New* in the sidebar, e.g. from Postman,
   Insomnia, Bruno, an OpenAPI description or a WSDL.
3. **Add an environment** for values that change, such as `baseUrl`, and use them
   as `{{baseUrl}}`. Mark passwords and tokens as secret to encrypt them.
4. **Test the response** under *Scripts*, e.g.
   `test('is created', () => { expect(res.status).toBe(201); });`
5. **Commit the folder** to git. Your team opens it in the app, and CI runs it
   with `clidog run ./my-collection --env Staging`.

### A request file

```toml
format = "cdog/request"
version = 1
name = "Create order"

[request]
method = "POST"
url = "{{baseUrl}}/orders"

[request.body]
type = "json"
content = '{ "tea": "Sencha", "grams": 100 }'
```

## Documentation

All of it is on the [documentation website](https://daedaleus.github.io/api_client/); its source is in [docs](docs).

| Page | Content |
|---|---|
| [User manual](https://daedaleus.github.io/api_client/manual/) ([Deutsch](https://daedaleus.github.io/api_client/de/manual/)) | First steps, requests, collections, environments, import, settings, shortcuts |
| [Secrets explained](https://daedaleus.github.io/api_client/manual/secrets.html) ([Deutsch](https://daedaleus.github.io/api_client/de/manual/secrets.html)) | Sharing passwords through git, without prior knowledge |
| [Scripting](https://daedaleus.github.io/api_client/scripting.html) ([Deutsch](https://daedaleus.github.io/api_client/de/scripting.html)) | Scripts, tests and flows in TypeScript |
| [Command line](https://daedaleus.github.io/api_client/cli.html) ([Deutsch](https://daedaleus.github.io/api_client/de/cli.html)) | Running collections and flows in CI, reports |
| [File format](https://daedaleus.github.io/api_client/format/v1.html) | The files of a collection |
| [Architecture](https://daedaleus.github.io/api_client/architecture.html) | Crates, ports and decisions |
| [Contributing](CONTRIBUTING.md) | Building, tests, commit format, releases |

## Privacy

Everything stays on your computer. The app only sends the requests you send,
without telemetry or tracking headers. The one exception is the look for a new
version: it asks GitHub once per start and can be switched off in the
[settings](https://daedaleus.github.io/api_client/manual/settings.html#about-cdog). Secrets are never stored in plain text in
the files of a collection.

## Contributing

Bug reports and ideas are welcome as
[issues](https://github.com/Daedaleus/api_client/issues), see
[CONTRIBUTING.md](CONTRIBUTING.md). Please report security problems privately,
see [SECURITY.md](SECURITY.md).

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

"Bruno", "Postman" and "Insomnia" are names of third-party products; this project
is not affiliated with them.
