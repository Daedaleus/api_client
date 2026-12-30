# Import and export

[Deutsch](../de/manual/import-export.md)

<!-- {% raw %} -->

All imports are in the *New* menu → *Import*. An import opens as a new,
[unsaved](collections.md#unsaved-collections) collection – try it out first,
then use *Save as …* to give it a folder. What could not be taken over is
listed after the import.

## Postman

*Postman collection …* reads an exported collection (v2.1 or v2.0 JSON):
folders, requests, headers, bodies, auth, variables, path variables and
switched-off query parameters. Scripts and tests are taken over as written
and run with the `pm` object ([Scripts from Postman and
Bruno](../scripting.md#scripts-from-postman-and-bruno)).

## Insomnia

*Insomnia export …* reads Insomnia's exports in format 5 (YAML, Insomnia 11
and later) and format 4 (JSON or YAML): request groups as folders with their
variables and auth, requests in Insomnia's order with query parameters,
headers, bodies, auth and redirect setting. The base environment gives the
collection's variables, its sub-environments become environments.
`{{ _.name }}` becomes `{{name}}`. Template tags such as
`{% response … %}` have no counterpart: they stay as text and are listed.
Scripts are taken over as written; `insomnia` is the same object as
Postman's `pm`. gRPC, WebSocket and Socket.IO requests and headers of
folders are not imported and listed; response examples, unit tests, mock
servers and cookies are left out.

## HAR (browser recording)

*HAR file …* reads a recording from the browser's developer tools
(*Network* → *Save all as HAR*): one request per entry, in the order
recorded, with headers and body. If the file says what each entry was
(Chrome, Edge), only XHR/fetch requests – the API calls – are taken over;
images, scripts and the like are counted. Headers the program sets itself
(`Host`, `Content-Length` …) are left out. A recording may contain cookies
and tokens: check the headers before you share the collection.

## Bruno

*Bruno collection (folder) …* reads a Bruno collection folder (`.bru`
files): folders and their settings, requests, environments (secrets marked
as secret variables, without values), path and query parameters, scripts
and tests. Bruno's `assert` blocks become tests.

## OpenAPI

*OpenAPI description …* reads an OpenAPI 3 or Swagger 2.0 description
(JSON or YAML): one request per operation, in folders by tag (with its
description as docs). The first server becomes the collection variable `baseUrl`. If there are several,
each also becomes an environment with its own `baseUrl`, so you switch between
them at the top right.

- **Parameters:** path parameters and required query parameters become
  `{{variables}}` of the request with their example, default or first allowed
  value. Optional ones are listed but switched off, and so are the further
  values of a list. Cookies become a `Cookie` header.
- **Bodies** are filled with the example of the description, or one built from
  the types. JSON is used if there is a choice. Further examples, variants and
  formats are in the docs.
- **Docs** of the request list parameters, body fields and all responses with
  type, allowed values, limits and description, and mark what is deprecated.
- **Examples** hold the responses the description shows; where it only
  describes the types, an example is built from them.
- **Responses** you receive are checked against the description: see
  [Checking responses](#checking-responses).
- **Auth** is taken from the security schemes, with placeholders like
  `{{token}}` or `{{clientId}}` (put the values into an environment). Auth that
  most operations or all requests of a folder share is set on the collection
  or folder, and the requests inherit it. If a request also needs an API key,
  that is added as a header or query parameter; with several API keys each
  variable is named after its security scheme.
- **Several files:** parts in other JSON or YAML files (`$ref: ./pets.yaml`)
  are read too. For a file on your computer these are files with a relative
  path, for a URL files on the same server, with the same login. Nothing else
  is opened or called.

Not taken over, but pointed out after the import: files that are missing or
somewhere else, a second login that is no API key (e.g. a client certificate),
and webhooks and callbacks, which the server sends.

For OAuth 2 the addresses and scopes come from the description. Two cases need
a look, and the app tells you after the import: the outdated *implicit* flow has
no token URL (the app uses signing in in the browser instead and suggests the
usual address), and *OpenID Connect* only names the address where the others
are listed.

### Checking responses

Every response of an imported request is compared with the description, without
a script. The tab **Schema** next to the response shows the result:

- **Problems:** a status that is not documented, a missing required field,
  another type, a value that is not allowed, a field the description rules out,
  or no JSON where JSON is documented.
- **Hints:** `null` in an optional field that is not documented to be `null`, and
  fields nobody documented. The response is still valid, but data
  that should not leave the server often shows up this way. A field described as
  *write only*, like a password, counts too.

Lengths, patterns and formats (`date`, `email` …) are not checked, nor are
headers and responses that are not JSON.

In a run, turn on **Check responses against the OpenAPI description**: every
request gets the test *OpenAPI schema*, which fails on problems, not on hints.
On the command line this is `clidog run … --check-schema`. Flows do not check it.

The app keeps what the description says in `.schema.json` in the collection;
commit it. A collection imported with version 0.7 or older gets it with the next
*Update from source*, as do new versions of the description.

## WSDL (SOAP)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/soap-dark.webp">
  <img src="../images/soap-light.webp" alt="A SOAP request with its XML envelope; in the response the value of grams is chosen, to check it in a test or keep it as a variable">
</picture>

*WSDL description (SOAP) …* reads the description of a SOAP service (WSDL 1.1),
usually found at the address of the service with `?wsdl` – that address also
works with *From a URL …*. Every operation becomes a `POST` request with the
complete XML envelope, filled with example values; you only change the values.

- **Address:** the server becomes the collection variable `baseUrl`. If the
  service offers several ports, e.g. SOAP 1.1 and 1.2, each becomes a folder.
- **Headers:** `Content-Type` and `SOAPAction` are set as the SOAP version
  needs them.
- **Docs** list the fields with type and allowed values, and what may be left
  out (all without `*`). Of alternatives the first one is in the XML.
- **Examples** hold the answer the description promises.
- **Several files:** schemas in other files (`.xsd`) are read like the
  parts of an OpenAPI description, with the same limits.

Not taken over, but pointed out after the import: files that are missing or
somewhere else, ports that do not use SOAP over HTTP, and *WS-Security*. A
user name with password can be added by hand to `soap:Header`, with variables
for the values; signed or encrypted messages, attachments (MTOM) and WSDL 2.0
are not supported. For old services in the *RPC/encoded* style the XML is a
starting point that may need type information added.

## From a URL

*From a URL (OpenAPI, WSDL, Postman) …* downloads a description or collection
(any of the file formats above) and imports it, e.g. `https://petstore3.swagger.io/api/v3/openapi.json`. A
relative server (`/api/v3`) is resolved against that URL.

If the server asks for a login (HTTP Basic), the app asks you for username
and password. Tick *Remember the login for later updates* to have it stored
with the [secrets](environments.md#secrets) of the collection: encrypted, and
readable only for their recipients – so your team can update without knowing
it by heart. It is only ever sent to the server you entered it for. *Secret
recipients* in the environment area lets you forget it. For the requests
themselves put the login into variables.

## Updating an imported collection

When the API changed, there is no need to import it again: *Update from
source* in the collection's menu compares the collection with a newer version
– *From a URL …* (the last address is suggested) or *From a file …*. You see
what would change **before anything is written**; *Take over changes* writes it.

- **New** requests are added in their folder.
- Name, method and URL, headers, body and docs of a request **follow the
  source unless you changed them**. Click such an entry to see it before and
  after.
- If your version and the source's differ, both are shown side by side.
  **Yours stays** unless you choose *Take the source's*. Decided once, it is
  not asked again until the source changes.
- **Auth, variables, scripts, settings, examples, environments and flows are
  never changed.** Variables that are new in the source are added.
- Requests that are **no longer in the source** stay and are listed, so you
  can delete them yourself. A request you deleted does not come back.

Collections imported before version 0.4 have no record of their source yet:
their first update adds what is new and shows every difference for you to
decide; from then on updates work as described.

A request belongs to the source by its method and path. If the path changes,
the update adds a new request. The app keeps this in the file `.source.toml`
([format](../format/v1.md#source-of-an-import)); commit it with the
collection. A login is never stored in it, but encrypted with the secrets.

## cURL

- *Paste cURL command …* turns a cURL command – from API documentation or
  the browser's developer tools (*Copy as cURL*) – into a new, unsaved
  request. Options without a counterpart are named.
- *Copy as cURL* in the request editor does the opposite.

## Export to Postman

*Export as Postman collection …* in a collection's menu writes the
collection as a Postman collection (v2.1) – to hand it to someone who uses
Postman. Folders, requests, headers, bodies, auth, variables, scripts (as
written) and the redirect, certificate and cookie settings of folders and
requests are included. **Secret values are never written**: secret
variables are exported without a value. What Postman has no place for –
time limits, the collection's own redirect, certificate and cookie
settings – is listed afterwards.
Importing the file again gives the same collection.

## Export as Playwright tests

*Export as Playwright tests …* in a collection's menu writes a
`.spec.ts` file for [Playwright](https://playwright.dev) – for teams that
already run Playwright in CI and want their API tests there too. Each
request becomes a test (folders become `test.describe` blocks) that sends
it with Playwright's `request` fixture, the way this app does:

- **Variables** of the collection, the **chosen environment**, folders and
  requests, with the same precedence; `{{variables}}` and path variables
  are filled in when the test runs.
- **Auth**: Basic, Bearer and API key (inherited as here).
- **Bodies**: JSON, text, form, multipart, GraphQL and files. Relative file paths
  are read from the folder in `COLLECTION_DIR` (default: where Playwright
  runs).
- **Scripts** run with the same API (`req`, `res`, `env`, `test`,
  `expect`); `test` and `expect` are Jest style in both. A status of 400 or
  above fails the test, as in the runner (`ALLOW_ERROR_STATUS` at the top
  of the file changes that).

- **Flows** become tests of their own below `Flows`; run only them with
  `npx playwright test --grep Flows`. `send`, `step`, `test.each`, `retries`
  and `dataFile` work as here. Data files are not copied: they are read from
  the `flows` folder in `COLLECTION_DIR`, so point that to the collection.

**Secrets are never written.** A secret is read from an environment
variable of the process instead (`apiToken` → `API_TOKEN`), and a
`.env.example` next to the file names them all (an existing one is kept).
Set them in CI or in a `.env` you do not commit.

Limits, listed after the export: OAuth 2, Digest and AWS auth are not sent;
scripts written for Postman's or Bruno's API (`pm`, `bru`) stay in the file
only as a comment, and so do flows with a syntax error or an `await` outside
their tests. Variables set by scripts carry over to the later tests
of the file while they pass – Playwright starts over after a failed test.
Run the tests with `npx playwright test` (needs `@playwright/test`; no
browser is needed for API tests).

<!-- {% endraw %} -->
