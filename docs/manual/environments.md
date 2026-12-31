# Variables, environments and secrets

[Deutsch](../de/manual/environments.md)

<!-- {% raw %} -->

## Variables

Write `{{name}}` in the URL, params, headers, body or auth fields; it is
replaced when the request is sent. An unknown variable stops the request
with a message naming it – nothing half-filled is sent.

Typing `{{` suggests the variables that apply, with their value and where it
comes from; arrows and **Enter** complete the name. This works in the URL,
params, headers, body and auth.

**What is in a variable?** Point at the field, or in the body at the variable
itself: a popup names its value and where it comes from, e.g. *environment
“Dev”*. Secrets stay hidden. If the app does not know a variable, it says so
there, and the field is underlined in red.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/variables-dark.webp">
  <img src="../images/variables-light.webp" alt="The mouse rests on the URL of a request; a small popup shows baseUrl with its value and the environment Staging it comes from">
</picture>

Variables can be defined in several places:

| Where | Applies to | Edited in |
|---|---|---|
| Collection | every request of the collection | click the collection → *Variables* |
| Environment | every request, while the environment is chosen | *Environment* in the navigation, or the environment picker → *Edit environment* |
| Folder | requests in the folder and its subfolders | click the folder → *Variables* |
| Request | this request only | the request's *Variables* section |
| Scripts | following requests of the collection, until it is closed | `env.set(…)` in a [script](../scripting.md) |

### Dynamic values

These need no definition; they are made anew each time they are filled in. The
app lists them under *Built-in values* wherever you edit variables; a click
copies one.

| Write | Sends |
|---|---|
| `{{$uuid}}` | a random UUID (also as `{{$guid}}` and `{{$randomUUID}}`) |
| `{{$now}}` | the current date and time, e.g. `2026-12-30T14:05:05` |
| `{{$today}}` | today's date, e.g. `2026-12-30` |
| `{{$timestamp}}` | seconds since 1970, e.g. `1798635905` (`{{$timestampMs}}`: milliseconds) |
| `{{$isoTimestamp}}` | date and time in UTC, e.g. `2026-12-30T13:05:05.007Z` |
| `{{$randomInt}}` | a whole number from 0 to 1000; `{{$randomInt 1 6}}`: from 1 to 6 |
| `{{$randomString}}` | 16 lower-case letters and digits; `{{$randomString 8}}`: 8 of them |
| `{{$randomEmail}}` | a random address at `example.com` |

Used twice in a request, `{{$uuid}}` gives two different values. To use one
value several times, set a variable in the script before sending:
`env.set('orderId', …)`. A variable of your own with the same name wins.

#### Time: earlier, later, elsewhere, in another form

After `$now` and `$today` you can write, separated by spaces and in any order:

| What | Example | Sends |
|---|---|---|
| Shifts | `{{$now +2h}}`, `{{$now -1d +30m}}` | `2026-12-30T16:05:05`, `2026-12-29T14:35:05` |
| A time zone | `{{$now utc}}`, `{{$now America/New_York}}` | `2026-12-30T13:05:05`, `2026-12-30T08:05:05` |
| `iso`: with the distance to UTC | `{{$now iso}}` | `2026-12-30T14:05:05+01:00` |
| A format in single quotes | `{{$now 'dd.MM.yyyy HH:mm'}}` | `30.12.2026 14:05` |
| All together | `{{$now +1d utc 'yyyy-MM-ddTHH:mm:ssZ'}}` | `2026-12-31T13:05:05Z` |

- **Units:** `s`, `m` (minutes), `h`, `d`, `w`, `mo` (months), `y`. Days and longer keep the
  time of day when summer time starts or ends.
- **Format:** `yyyy`, `yy`, `MM`, `dd`, `HH`, `mm`, `ss`, `SSS` (milliseconds) and `XXX`
  (distance to UTC). Everything else stays as you write it.
- **Time zone:** without one it is the computer's. On a build server that is usually UTC, so
  name the zone if it matters.
- **`$today`** starts at midnight: `{{$today +8h 'yyyy-MM-ddTHH:mm:ss'}}` is 8 o'clock today.
- `$timestamp`, `$timestampMs` and `$isoTimestamp` can be shifted, too: `{{$timestamp -1h}}`.
- In a URL, `+` means a space to many servers. Use `utc` there instead of `iso`.

In [scripts](../scripting.md) the same is `cdog.now('+2h utc')`, `cdog.uuid()` and so on.

### Which value wins

The more specific place wins: **collection < environment < sub-environment <
outer folder < inner folder < request < scripts**. So a request variable overrides the
environment, and a value a script set (e.g. a fresh token) overrides
everything. Variables set by scripts are kept in memory only and never
written to disk.

## Environments

An environment is a set of variables you switch between – *Dev*,
*Staging*, *Production*. Each is a file in `environments/`.

The environment picker sits at the top right (for requests of a
collection). **Ctrl+E** jumps to it. Choose *No environment* to send without
one. The choice is remembered per collection.

Give an environment a **colour** in *Edit environment*, e.g. red for
production and green for development. It marks the picker and the column in
the table. The colour is part of the environment's file, so everyone who
shares the collection sees the same one.

### Stages and roles: sub-environments

An environment can belong to another one, e.g. *DEV* with *Participant* and
*Customer*. The inner one takes over all variables, secrets and the colour of
the outer one and adds or overrides its own. So the server address is set once
in *DEV*, and each role only has its login:

| | `baseUrl` | `user` |
|---|---|---|
| DEV | `https://dev.example.com` | |
| DEV / Participant | *inherited* | `paula` |
| DEV / Customer | *inherited* | `carl` |

Create one with the **+** in the column of the outer environment, or choose
**Belongs to** in *Edit environment*. The picker shows the full name. An
environment others belong to can only be deleted once they are gone or moved.
On the command line, use `--env DEV/Customer`.

### All environments side by side

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/environments-dark.webp">
  <img src="../images/environments-light.webp" alt="The variables of a collection as rows; columns for the collection, Production, Staging and its sub-environment Customer">
</picture>

*Environment* in the navigation shows every variable of the collection as a
row, with a column for the collection and one per environment.

- An empty field **inherits** the value of the collection or of the
  environment it belongs to. Type to set a value,
  empty the field to inherit again. **Ctrl+S** or *Save* writes all changes.
- **Missing** marks a value that requests need and that neither the
  environment nor the collection has. The list above the table leads to
  those requests. Variables that a script or a flow sets with a fixed name
  (`env.set('token', …)`) are not reported.
- The lock next to a value turns it into a secret. A stored secret shows as
  dots; typing replaces it.
- The page also lists who can read the secrets, and explains for the variable
  you click which value wins – for the request in front, if there is one.

The pencil in a column opens that environment alone: rename or delete it, or
switch variables off.

## Secrets

Tokens, passwords and API keys belong into **secret** variables: tick
*Secret* in the variable's row. That works in environments as well as in the
collection, a folder or a request. Take an environment for values that differ
between servers, the collection for those that are the same everywhere.

New to this? [Secrets explained](secrets.md) starts from the beginning.

- The value is stored **encrypted** in the folder `secrets`, never in plain
  text: `<environment>.age` for an environment, `.collection.age` for the
  collection with its folders and requests. The other files only say that the
  variable is secret.
- The app never shows a secret's value; the field stays empty. Typing a new
  value replaces it, leaving it empty keeps the old one.
- Secret values are hidden in the URL preview and in the [history](history.md).

Encryption uses [age](https://age-encryption.org/). Your own key is created
on first use in the app's configuration folder – never in the collection.

### Sharing secrets with a team (and CI)

Secrets are encrypted for every **recipient** listed in `.age-recipients`
in the collection folder, so the encrypted files can be committed and every
recipient can decrypt them.

1. A team member copies their public key: key button at the top
   right (*Secret recipients*) → *Your public key* → *Copy*.
2. You add it under *Recipients* (an `age1…` key, or an SSH key
   `ssh-ed25519 …` / `ssh-rsa …`) and save. Every secret is encrypted anew
   for the new list.
3. Commit `.age-recipients` and `secrets/`. The team member pulls and can
   use the secrets.

Do not remove your own key from the list – the dialog warns you – or you
can no longer decrypt the secrets yourself.

For CI, create a key for the pipeline, add its public key as a recipient,
and give the pipeline the private key in the environment variable
`CDOG_IDENTITY` ([command line runner](../cli.md)). Unencrypted SSH
keys in `~/.ssh` (`id_ed25519`, `id_rsa`) are used too; other age and SSH keys
[you add yourself](secrets.md#using-keys-you-already-have).

If a secret cannot be decrypted (no matching key), plain variables keep
working; a request that uses the secret stops with a message saying why.

<!-- {% endraw %} -->
