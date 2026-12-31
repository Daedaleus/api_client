# Getting started

[Deutsch](../de/manual/getting-started.md)

<!-- {% raw %} -->

## The window

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/request-dark.webp">
  <img src="../images/request-light.webp" alt="The window with the collections on the left, a POST request with a JSON body and below it the response with status 201">
</picture>

- **Header:** choose a [project](collections.md#projects-collections-that-belong-together)
  to see only its collections, find a request
  (**Ctrl+K**) and switch the [environment](environments.md).
- **Navigation (far left):** *Requests*, [*Flows*](collections.md#flows-tests-over-several-requests),
  [*Runs*](collections.md), [*Environment*](environments.md#all-environments-side-by-side),
  the [*History*](history.md) and the [*Settings*](settings.md). Flows, runs
  and environments belong to one collection; with several open, choose it at
  the top of the area.
- **Sidebar:** your open collections as a tree. The folder button opens
  a collection, the *New* menu creates requests and collections and
  imports from other tools.
- **Tabs (top):** every open request has a tab. A dot marks unsaved
  changes.
- **Editor:** method and URL, below them the sections *Params*, *Headers*,
  *Body*, *Auth*, *Variables*, *Settings*, *Scripts* and *Docs*, for saved
  requests also *Examples*.
- **Response (below the editor):** status, time, size, and the body,
  headers, script log and test results.

## A first request

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/start-dark.webp">
  <img src="../images/start-light.webp" alt="The start page with a field for the URL, the collections opened last and the formats to import">
</picture>

You do not need a collection to try an API. While no request is open, the
start page asks what you want to send:

1. Paste a URL, e.g. `https://petstore3.swagger.io/api/v3/pet/1`, and press
   **Enter**. It opens as an unsaved tab (a *scratch* request). Without
   `http://` or `https://`, `http://` is assumed.
2. Choose the method and press **Send** or **Ctrl+Enter**.

The start page also takes a method in front of the URL (`POST https://…`), a
cURL command (**Shift+Enter** for a new line) and a link to an API description,
which it [imports](import-export.md). If it takes a link for the wrong thing,
the other way is offered below the input. Below that are the collections you
opened last and the formats you can import. For an empty request, press
**Ctrl+N**. To see the page again, close all tabs.

Scratch requests are not saved. To keep a request, create it in a
collection (next section) – or open an [imported](import-export.md)
collection.

## Your first collection

A collection is a folder on your disk.

1. *New* → *New collection …*, choose an empty folder and a name.
2. In the sidebar, use **+** next to the collection (or its menu ⋯) to add a
   request or a folder.
3. Edit the request and press **Save** or **Ctrl+S**.

Each request is one TOML file in that folder. Put the folder under git and
your team gets every request with a normal pull. See
[Collections](collections.md).

To open an existing collection, use the folder button in the sidebar. Open
collections and tabs come back when the app starts – unsaved changes and
scratch requests included. Passwords, tokens and keys typed directly into a
tab are not kept that way (`{{variables}}` are); put them into
[secret variables](environments.md#secrets).

## Reading the response

- **Status** is coloured by its class (2xx green, 4xx/5xx red), with time
  and size.
- **Body:** JSON and XML are shown formatted; JSON, XML, HTML, JavaScript and CSS have
  syntax colours. Parts can be folded, and **Ctrl+F** searches in it. Very large bodies are shown truncated, binary
  bodies are not shown.
- **Filter JSON:** a JSONPath such as `$.items[*].id`, `$..name` or
  `$.items[-1]` narrows a JSON body down to what it selects (members,
  `[0]`, `[*]`, `..`, slices like `[1:3]`, lists like `[0,2]`). Filters pick
  elements by their content: `$.items[?(@.price > 10 && @.stock)]`, with
  `== != < <= > >=`, `&&`, `||`, `!` and the functions `length`, `count`,
  `match`, `search` and `value` ([RFC 9535](https://www.rfc-editor.org/rfc/rfc9535)).
  A path alone (`@.stock`) asks whether the member exists, not whether it is true. *Copy body* or
  *Copy result* puts the body or the selection on the clipboard.
- **Use a value:** click a value in a JSON or XML body. *Check in a test* and *Keep
  as variable* add the matching line to the request's
  [script](../scripting.md) after the response; it runs from the next time
  you send. *Copy path* copies its JSONPath, or for XML the
  path [scripts](../scripting.md#xml-and-soap) use. Not while a filter is active.
- **Save …** writes the body exactly as received – also binary data and
  bodies too large to show – to a file you choose. The app keeps the bodies
  of the last 20 requests in memory for this; responses opened from the
  history cannot be saved.
- **Headers** as received.
- **Log** and **Tests** appear when [scripts](../scripting.md) wrote to the log
  or ran tests; the tab shows how many tests passed.
- **Schema** appears for requests from an OpenAPI description and says whether the
  response [fits it](import-export.md#checking-responses).
- **Compare** shows what changed [since an earlier
  response](requests.md#comparing-responses), and *Save as example*
  [keeps a response](requests.md#examples).
- **Request failed** means there was no response (e.g. the server could not
  be reached); the message says why.

When a URL contains `{{variables}}`, the line *Sent to:* below it shows the
URL as it will be sent, and unknown variables are listed. Point at a field to see
[every variable in it with its value and origin](environments.md#variables).

<!-- {% endraw %} -->
