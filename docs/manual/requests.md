# Requests

[Deutsch](../de/manual/requests.md)

<!-- {% raw %} -->

## Method and URL

Any method can be used, also non-standard ones like `PROPFIND`. The URL may
contain `{{variables}}` anywhere ([Variables](environments.md)).

## Params

The *Params* section shows two tables:

- **Query parameters** – the `?name=value` pairs of the URL. The table and
  the URL stay in step: typing in either changes the other. Switching a
  parameter off removes it from the URL; it is kept with the request (not
  sent) and can be switched on again.
- **Path variables** – a path segment starting with a colon, as in
  `{{baseUrl}}/users/:id`, becomes a path variable with its own value field.
  When sending, `:id` is replaced by the value (which may contain
  `{{variables}}`). A port like `localhost:8080` is not a path variable.

## Headers

Rows of name and value; switched-off rows are kept but not sent. Names and
values may contain `{{variables}}`. A JSON or text body gets a matching
`Content-Type` automatically unless you set one.

*Edit as text* turns the table into plain text with one `Name: value` per
line – handy for pasting many headers at once, e.g. from the browser's
developer tools. A line starting with `//` is switched off; `name=value`
works too. *Edit as table* switches back. The same is offered for query
parameters and form fields.

## WebSocket

With a `ws://` or `wss://` URL (also from a variable) *Send* becomes
*Connect*. Headers, authentication, cookies, certificates and proxy work as
for other requests; Digest authentication does not. The panel below the
request shows how long the connection has been open and logs the messages of
both directions with time and size, of binary ones only the size; it keeps
the last 1000 entries and is not saved. Below the log you write the message;
*Send message* (or `Ctrl+Enter`) sends it as text, with `{{variables}}`
filled in. It is the same as the request's *Body*, where you can also choose
JSON or GraphQL.

A WebSocket request is saved like any other; its body is the message.
Scripts do not run, connections are not in the history, and collection runs
and flows cannot use them. Closing the tab closes the connection.

### SignalR hubs

For a SignalR hub (ASP.NET Core) write its address with `signalr://` instead
of `http://`, or `signalrs://` instead of `https://`, e.g.
`signalrs://shop.example/chathub`. *Connect* asks the hub how to connect and
agrees on the protocol; the app also keeps the connection open.

A message calls a method of the hub, with its name and arguments in JSON:

```json
{"target": "SendMessage", "arguments": ["Alice", "Hello"]}
```

The answer has the same `invocationId`, which the app numbers unless you write
your own. For a method that streams its results add `"type": 4`. What the
hub calls on your side appears in the log as received, pings do not.

If the hub refers to another server (Azure SignalR Service), the app connects
there with the token it was given; your own headers are not sent to it. Hubs
that only speak the binary form, such as those of Blazor Server apps, refuse
the connection; for them read captured messages as described below.

## SignalR and Blazor messages

Blazor Server apps and other SignalR hubs talk over a WebSocket, mostly in a
binary format that a proxy or the browser's developer tools show as
gibberish. *New ▸ Read SignalR/Blazor message …* makes it readable: paste one
or more messages as hex, Base64 or JSON and choose *Read*. A whole recording
may be pasted, too; the messages are then listed one by one.

- Every message shows what it is, the method it calls and its arguments.
- For Blazor the arguments have names. A click or an input is a
  `BeginInvokeDotNetFromJS` with `DispatchEventAsync`: `eventName` says what
  happened and `eventHandlerId` which handler of the page it is for.
- `JS.RenderBatch` is what the server changes on the page: new parts appear as
  HTML, with the ids of their event handlers.

Copy the bytes of the message, not the text shown for them, and begin with the
first byte: every binary message starts with its length. Nothing is sent
anywhere or saved. The calls of Blazor are internal to it and can change with
its version; what the app does not know is shown as it is. To connect to a
hub yourself, see [SignalR hubs](#signalr-hubs).

## gRPC

A URL like `grpc://localhost:50051/shop.Orders/Get` calls the method `Get` of
the service `shop.Orders`; `grpcs://` does so with TLS. The body (JSON) is the
message, headers are sent as metadata.

**Methods …** in the URL bar shows what can be called next to the request, so
the URL only needs the server (`grpc://localhost:50051`). Choosing a method completes the URL and
fills an empty body with an example message; what you have written stays.

Which methods there are and how the messages look, the app learns from

1. the `.proto` files in the collection's folder `protos` (imports are
   relative to it), else
2. the server itself, if it has *server reflection* turned on. The app then
   asks it before every call, with the same metadata.

The list shows both together and says where the schema comes from. It stays
open until you close it, so you can try one method after the other.

The answer is shown as JSON. The gRPC status is in the header `grpc-status`;
the status shown is the HTTP status that means the same (`NOT_FOUND` → 404),
so tests and collection runs work as usual. If a call fails without a message,
the body says why.

Streams: if the method takes several messages, write them as a list. If it
returns several, they are shown as a list once the server has finished; a
stream that does not end runs into the time limit. Digest and AWS
authentication, cookies and exporting as cURL or code do not work for gRPC.

## Body

| Type | What is sent |
|---|---|
| None | No body. |
| JSON | The text as typed (checked for valid JSON while typing), `Content-Type: application/json`. |
| Text | The text as typed, `Content-Type: text/plain`. For XML and SOAP too; set their `Content-Type` under *Headers* (a [WSDL import](import-export.md#wsdl-soap) does). |
| Form | URL-encoded fields (`application/x-www-form-urlencoded`). |
| Multipart | Text fields and files (`multipart/form-data`). |
| GraphQL | Query, variables (a JSON object) and operation name as the JSON that GraphQL servers expect, `application/json`. Set the method to `POST`; that is what most servers want. |
| File | The contents of a file, as they are. |

JSON and text bodies have syntax colours; a text body is recognised as XML,
HTML or JSON by how it starts. `{{variables}}` stand out in their own colour; `{{` suggests them, and pointing at
one shows its value ([more](environments.md#variables)).
XML is checked while you type; after `<` the editor suggests the elements the text
already has, after `</` the end tag.

File paths can be relative: they start at the collection folder, so the
request works for everyone on the team who has the files in the same place.

## Auth

| Type | What happens |
|---|---|
| Inherit | The auth of the innermost folder that sets one, else the collection's. |
| None | No authentication, even if folders or the collection set one. |
| Basic | User name and password as `Authorization: Basic …`. |
| Bearer token | `Authorization: Bearer <token>`. |
| API key | A header or query parameter with the key. |
| Digest | User name and password (HTTP Digest, MD5 or SHA-256): the request goes out without credentials first; if the server answers 401 with a Digest challenge, it is sent again with the answer. |
| AWS Signature v4 | Access key ID, secret access key, optional session token, region and service (e.g. `execute-api`, `s3`): the request is signed right before it is sent. File and multipart bodies are not part of the signature (`UNSIGNED-PAYLOAD`, which S3 accepts). |
| OAuth 2 | A token is fetched and sent as bearer token: *client credentials*, or *authorization code* where you sign in in your browser (with PKCE), or *username and password*, which older and in-house servers still use. The token is reused by all requests with the same settings until it expires; see below. |

Put credentials into [secret variables](environments.md#secrets) and use
`{{token}}` in the auth fields, so they are never stored in plain text.

**OAuth 2 tokens** are kept in memory only, never in a variable or a file. One
sign-in serves all requests of an environment, also those that need fewer
scopes; a request that needs another scope signs in for it. If the server does
not say how long a token is valid, it is reused for a minute, and after signing
in in the browser until the app is closed.

## Variables

Variables of this request only; they override all others except the ones
scripts set ([which value wins](environments.md#which-value-wins)).

## Settings

**Check TLS certificate:** on by default. Switching it off (per request,
folder or collection) accepts any certificate – only for test servers with
self-signed certificates. A warning stays visible while it is off.

**Redirects:** followed by default (up to 10), and the last response is
shown. *Do not follow* shows the redirect response itself (3xx with its
`Location` header).

**Time limit:** how many seconds the whole request may take, including
reading the response; 30 by default. A request that takes longer fails with
a time-out.

**Cookies:** on by default – see [Cookies](#cookies). *Off* neither sends
the collection's cookies nor keeps the ones the server sets.

All these settings are inherited: a request set to *Inherit* (or with an
empty time limit) uses the innermost folder that sets it, else the
collection, else the default. Folders and the collection set them in their
*Settings* section.

## Cookies

Cookies a server sets are kept – one cookie jar per collection, and one for
requests outside a collection – and sent with the following requests like a
browser would: to the matching domain and path, not after they expire,
`Secure` ones only over HTTPS (or to your own machine). So a login that
sets a session cookie works for the requests after it, also when the
cookie comes with a redirect. The CLI runner keeps cookies during a run.

Cookies survive a restart: they stay on your machine, in the app's data
folder and encrypted with your own key, never in the collection – also
session cookies, so a login lasts until the server ends it or you delete
the cookie. Imported collections that are not saved yet keep theirs in
memory only. A `Cookie`
header you set on a request yourself replaces the jar's cookies for that
request.

*Cookies …* in a collection's menu (or *View cookies …* in the *Settings*
tab of a request, also of one without a collection) shows the cookies – name, value,
domain, path and when they expire – and lets you add, edit and delete them
or delete all (for example to sign in again).

## Examples

*Save as example* on a response keeps it – status, headers and the
complete body – with the request, e.g. the answer for a successful login
and the one for a wrong password. The *Examples* tab of a saved request
lists them; pick one to see it like a response, or delete it. Examples are
stored in a file next to the request (`login.examples.toml`), so they are
versioned and reviewed with the API. Only responses with a text body can be
kept (not images or other binary data). Postman's saved responses are
imported as examples and exported again.

## Comparing responses

*Compare* beside the response's headers shows what changed since an earlier
response: red lines were only there before, green ones are new. Choose what to
compare with: the last five responses in this tab, with time and environment, or an
example of the request. So to compare *Dev* and *Prod*, send, change the
environment and send again. The order of the fields in JSON does not count, and
headers that differ are listed, too.

## Docs

What a request is for, which parameters it expects, how it fits into a
flow – in Markdown (headings, lists, `code`, tables, links). *Preview* shows
it formatted, *Edit* the text. Folders and the collection have their own
*Docs* in their settings. The text is stored in the request, folder or
collection file, so it is versioned and reviewed with the API.

Imported collections keep their documentation: Postman and Insomnia
descriptions, Bruno `docs` blocks, OpenAPI descriptions; the Postman export
writes it back as descriptions. Docs from other people are shown safely:
HTML and scripts in them are removed, images are not loaded (that would
contact a server), and links do not open inside the app – their address
appears when you point at them.

## Scripts

TypeScript or JavaScript before the request and after the response, with
tests: see [Scripts and tests](../scripting.md).

## Copy as cURL or code

*Copy as cURL* puts the request – variables filled in, inherited auth
applied – on the clipboard as a cURL command. *As code …* next to it copies
the same request as code: JavaScript (`fetch` or axios), Python
(`requests`), Go (`net/http`) or HTTPie. Redirects, the time limit and a
switched-off certificate check carry over; files are referenced by their
path. An OAuth 2 token is never fetched for this – the code contains a
placeholder instead. An AWS Signature v4 is made when copying, so the copied request is
valid for a few minutes. Digest needs the server's challenge: cURL
(`--digest`), HTTPie and Python (`HTTPDigestAuth`) answer it themselves;
for JavaScript and Go a comment says that it has to be added.

<!-- {% endraw %} -->
