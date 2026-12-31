# User manual

[Deutsch](../de/manual/README.md)

<!-- {% raw %} -->

How to work with CDog (short for *Courierdog*), the desktop API client whose
collections are plain files in a folder – made to live in git next to your
code. No account, no cloud: everything stays on your machine.

> The app is in early development. Downloads for Windows, Linux and macOS:
> [latest release](https://github.com/Daedaleus/api_client/releases/latest);
> or build it from source ([CONTRIBUTING.md](https://github.com/Daedaleus/api_client/blob/main/CONTRIBUTING.md)).

## Contents

1. [Getting started](getting-started.md) – the window, a first request,
   reading the response.
2. [Requests](requests.md) – URL, params and path variables, headers,
   bodies, auth, settings.
3. [Collections](collections.md) – collections and folders on disk,
   organising them, running them, comparing roles, trying values, flows, what
   folders pass on.
4. [Variables, environments and secrets](environments.md) – `{{variables}}`,
   built-in values such as time and UUID, which value wins, environments, encrypted secrets for a team.
5. [Secrets explained](secrets.md) – public and private keys, step by step.
6. [Scripts and tests](../scripting.md) – TypeScript before the request and
   after the response, tests, scripts from Postman and Bruno.
7. [Import and export](import-export.md) – Postman (also export),
   Insomnia, HAR, Bruno, OpenAPI, WSDL (SOAP), cURL.
8. [History](history.md) – every request you sent.
9. [Keyboard shortcuts](shortcuts.md)
10. [Settings](settings.md) – language, proxy, extra CA certificates,
    client certificates, new versions.
11. [Command line runner](../cli.md) – running a collection in CI.

Reference: [collection file format](../format/v1.md).

## Language and theme

The interface is in English and German; the app follows the language of the
operating system unless you choose one in the [settings](settings.md). The same goes
for the light and the dark theme.

<!-- {% endraw %} -->
