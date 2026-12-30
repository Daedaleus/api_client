# Collections

[Deutsch](../de/manual/collections.md)

## A collection is a folder

```
my-api/
├── collection.toml        name, order, collection variables and auth
├── .age-recipients        who secrets are encrypted for (see Secrets)
├── environments/
│   ├── dev.toml
│   └── staging.toml
├── secrets/
│   └── dev.age            encrypted secret values of "dev"
├── auth/
│   ├── folder.toml        name, order, folder variables and auth
│   └── login.toml
└── health.toml
```

Every request is a small, readable TOML file; folders are directories. The
format is documented in [docs/format/v1.md](../format/v1.md). You can edit
files by hand or with other tools – the app reads them anew and keeps
comments and unknown keys when it saves.

A file the app cannot read is listed under the collection (*Not loaded*)
instead of stopping the whole collection; it is never overwritten. The
message goes away as soon as the file is repaired: the app reads its
collections again when its window gets the focus, or with *Reload* in the
collection's menu. Open requests follow, except those with unsaved changes.
Files from a newer version of the format are shown read-only.

## Projects: collections that belong together

A project groups collections, e.g. all APIs of one customer. Choose it at the
top left: the app opens its collections and shows only them. *No project (all
collections)* shows everything that is open.

- **New project …** asks for a folder and writes a `project.toml` into it.
  Open collections inside this folder are added right away.
- **Add collection** in the project menu, or *Add to project* in the menu of a
  collection, adds others. *Remove from …* takes one out; its files stay.
- What you create or save while a project is chosen is added to it. When you
  open another collection, the app asks first, because the file is shared.
- Unsaved imports are shown in every project until you save them.

Commit `project.toml` ([format](../format/project-v1.md)) and your team can use
it: **Open folder** on it opens the project. The app reads the file again when
its window gets the focus and opens collections that were added. Collections
are listed relative to the file, so they need the same place on every machine;
the simplest way is to keep them in the same repository. The app says which
ones it cannot find.

Environments and variables still belong to each collection.

## Organising

From the menu ⋯ of a collection, folder or request (or a right click):

- **New request**, **New folder** – inside the collection or folder.
- **Rename** – changes the display name; the file or folder on disk keeps its
  name. A renamed collection has the new name for everyone who shares it.
- **Duplicate** – copies a request, or a folder with everything in it, right
  after the original; the copy gets new ids.
- **Move** – *Up* and *Down* within the folder, *To folder …* into another
  folder or the top level. With the mouse, drag a request or folder: the
  line above or below a row shows where it lands, the outlined folder means
  into it.
- **Delete** – moves the file or folder to the system trash, never deletes
  it for good.

The arrow in front of a collection or folder folds it. The app remembers which
collections are folded; the filter also searches those.

The order of the tree is stored in `order` in `collection.toml` and
`folder.toml`. Entries not listed there (e.g. added by hand or by a git
merge) are shown after the listed ones, sorted by name.

## Finding requests

- **Ctrl+K** opens a search over all open collections: type words from the
  request's name, URL, method, folder or collection; arrows and **Enter**
  open the request.
- The **filter** field above the tree narrows the tree down to matching
  requests and folders.

## Running a collection or folder

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/runs-dark.webp">
  <img src="../images/runs-light.webp" alt="A finished run: six requests with status and time, and the tests of the last one">
</picture>

*Runs* in the navigation, or *Run …* in the menu of a collection or folder,
sends all its requests one after another, in tree order, with the
environment chosen at the top right. The results fill a table: a row per
request, a column per iteration.

- **Data file** (CSV or JSON): one iteration per row; the columns become
  variables and win over environment, collection, folder and request
  variables.
- **Iterations** and **delay** between requests (milliseconds).
- **Stop at the first failure**; **status 400 and above counts as passed**
  for APIs where an error status is the expected answer.

**Stop** cancels the run after the current request. Click a result to see its
tests; **Open response** shows it in a tab, and **Repeat only this one**
sends that request again with the data of its iteration. The same runs work in CI with the
[command line runner](../cli.md).

## Comparing roles

Who may do what? *Compare roles …* in the menu of a collection or folder, or
the switch at the top of *Runs*, sends the same requests with several
[environments](environments.md#stages-and-roles-sub-environments), e.g.
*DEV / Customer* and *DEV / Guest*. The table has a row per request and a
column per role, with the status and size of each answer; requests whose roles
got different statuses are marked.

- **Send first**: a request or folder every role starts with, usually its
  login. Cookies and variables set by scripts stay within a role and are
  forgotten afterwards, so nobody works with the session of somebody else.
- **Only requests that read** is on at first and leaves out everything but
  GET, HEAD and OPTIONS. Switch it off to include requests that create, change
  or delete – they are then sent **once per role**.
- **Record as expected** keeps the statuses in `.access.toml` in the
  collection. From then on a comparison marks every answer that differs. Click
  an answer to change its **expected status**, e.g. to `403` where a guest
  wrongly got `200`: it stays red until the server is fixed.

Commit `.access.toml` and check it in CI with
[`clidog access`](../cli.md#access-of-roles).

A status says little about the content: compare the sizes too, and open an
answer if in doubt. With OAuth 2 and signing in in the browser each environment
has a sign-in of its own, but the browser may silently use the account that is
already signed in there. Sign out in between.

## Trying values

What does the API answer for the ids 1 to 200? *Try values …* in the menu of a
request, or the switch at the top of *Runs*, sends a saved request once per value:

- **Place**: where the values go – a path variable, a query parameter, a value in
  a JSON body, a form field, a header or any variable the request uses. Everything
  else stays as saved, scripts and authentication included.
- **Values**: a **range of numbers** (`001` keeps its zeros) or a **list** with one
  value per line, at most 1000. In a JSON body text stays text, and a number stays
  a number if the value is one.
- **Pause between requests** is 100 ms at first, so that no server is flooded.
  **Stop** ends it after the current request.

The table shows status, size and time per value. From five answers on, a dot marks
what is unlike the others: a rarer status, an unusual size among answers with the same
status, or a far slower answer. **Only notable ones** hides the rest. That is a hint,
not a verdict – click a value to see its answer.

These requests are not added to the history. Requests that create, change or delete
something do so once per value. Only test servers you are allowed to test.

## Flows: tests over several requests

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/flow-dark.webp">
  <img src="../images/flow-light.webp" alt="A flow that signs in, orders tea and cancels the order, with the steps of its last run">
</picture>

*Flows* in the navigation, or *Flows …* in the menu of a collection, opens
its flows next to the tree of requests. A flow is a small TypeScript file that sends several requests of the collection and checks the
responses, e.g. sign in, create an order, delete it again
([what flows can do](../scripting.md#flows)).

- **New flow …** creates one with an example that sends the first request.
  The editor marks mistakes and suggests names while you type: the API,
  TypeScript, in `send('…')` the requests of the collection with their
  folders, and in `env.get('…')` its variables. **Ctrl+Space** asks for
  suggestions. The plus next to a request in the tree adds a line that sends
  it.
- **Run flow** and **Run all** save first, then run with the
  environment chosen at the top right. The last run shows every test with
  its time; open one to follow its steps and requests like stations of a
  line, with their checks and log lines. Click a request to open it with the
  response it got. Failed tests are open already and lead to the failed line.
- You can leave a flow unsaved to look something up: the text stays, also
  after a restart.
- **Delete** moves the file to the trash.

Flows are files in the collection's `flows` folder, so they go into git with
it. They also run in CI with the [command line runner](../cli.md#flows).

## What folders and the collection pass on

Click the name of a collection or folder to open its page as a tab, next to
the tabs of requests. (The arrow in front only folds.) An
unsaved change is marked with a dot in the tab and saved with **Ctrl+S**. The
page has these sections:

- **Variables** for every request inside.
- **Auth**: requests set to *Inherit* use the innermost folder's auth, else
  the collection's.
- **Scripts** that run around every request inside: before sending from the
  outside in (collection, outer folders, inner folders, the request), after
  the response in reverse order ([Scripts](../scripting.md)).
- **Settings**: certificate check, redirects, time limit and cookies, inherited
  the same way ([what they do](requests.md#settings)).

## Unsaved collections

An [imported](import-export.md) collection first lives in a temporary folder
and is marked *not saved* in the sidebar. It disappears
when you close it or quit the app; the app asks before. Click *not saved* (or *Save as …* in its
menu) to move it to a folder of your choice.

## Closing

*Close collection* in its menu closes it in the app; nothing on disk
changes.
