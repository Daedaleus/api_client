# Compatibility and migration

<!-- {% raw %} -->

Collections live in git for years and are shared by people with different
versions of the app. These rules keep them, and everything else the app
stores, usable. They apply from 0.5 on.

## What users can rely on

- **A newer version opens everything an older one wrote.** Without an end date:
  support for old files is never removed.
- **Opening changes nothing.** Older files are migrated in memory; a file is
  written only when the user saves it.
- **An older version never damages a newer collection.** It ignores and keeps
  keys it does not know, and shows files of a newer format version read-only.
- **Nothing is overwritten that could not be read.** It is kept as a backup or
  the action is refused.
- Updating and going back one version is possible, but new features are missing
  there.

## Changing a stored format

| Change | What to do |
|---|---|
| New optional key, older versions work without it | Nothing: keep `version`. A missing key means what the app did before. |
| New value of an existing key, renamed or removed key, other meaning | Raise `version` of that kind of file, migrate older ones in memory. Raise it alone, not for all kinds together. |
| Whole file type, folder, variable or program renamed | Read both names from then on. If possible, release a version that reads the new name before one writes it. |

Older versions refuse to edit a file with a higher `version`, so raising it
affects teams that update at different times: prefer an additive change, and
name it in the release notes as breaking (`!` in the PR title).

## What is stored where

| What | Marked by | Newer than the app | Unreadable |
|---|---|---|---|
| Collection, folder, request, environment, examples, source, project | `format`, `version` | read-only | reported, left alone |
| Expected statuses per role (`.access.toml`) | `format`, `version` | reported, left alone | the same |
| Documented responses (`.schema.json`) | `format`, `version` | reported, left alone | the same |
| Secrets (`.age`) | `format`, `version` inside | not used, left alone until every value is entered again | the same |
| Keys: `identity.txt` (age key file), `keys/` (SSH keys as they came, passphrases as secrets) | – | lines and files it does not know are left alone | reported |
| Settings | `format`, `version` | used, backup before saving | reported, backup before saving |
| History | `version` per line | line skipped, backup before trimming | the same |
| Window state (open tabs, sizes) | – | checked, otherwise the default | the default |

## Checked by tests

`crates/cdog_storage/src/tests/fixtures/released/<version>` holds files as that
version wrote them. A test opens and saves them with the current code. **They
are never edited:** if a change breaks the test, the code is wrong, not the
file. A release that changes a stored format adds a folder of its own.

<!-- {% endraw %} -->
