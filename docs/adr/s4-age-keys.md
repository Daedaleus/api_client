# ADR S4: age key handling

Status: accepted (2026-11-20). Issue #12.

## Context

Secrets in environments (tokens, passwords, API keys) must be committable to
git without being readable there, and shareable with several people and CI
([age](https://age-encryption.org/), multiple recipients). Private keys must
never end up in the collection folder.

## Decisions

1. **Own key (identity) in the app's config folder** as a plain age key file
   (`identity.txt`, e.g. `%APPDATA%\<app id>\identity.txt`), created on first
   use. It is protected by the operating system's user account, like
   `~/.ssh` keys. `CDOG_IDENTITY_FILE` points to another file (other
   location, isolated end-to-end tests). A passphrase or the OS keychain may
   be added later as an option.
2. **Further identities:** the environment variable `CDOG_IDENTITY`
   (content of an age key file, for CI) and the unencrypted SSH keys
   `~/.ssh/id_ed25519` and `~/.ssh/id_rsa`, if present. Passphrase-protected
   SSH keys there are skipped.
   Since 0.8 the user can add keys in the app (file or pasted text): age keys
   are appended to `identity.txt`, whose first key is the own one, so older
   versions read them too. SSH keys are copied unchanged to the folder `keys`
   beside it; the passphrase of a protected one is stored next to it,
   encrypted for the own key. That protects a copied `keys` folder, not a
   copied configuration folder – the same level as decision 1.
3. **Recipients** in `.age-recipients` in the collection root: one public key
   per line, `age1…`, `ssh-ed25519 …` or `ssh-rsa …`; `#` starts a comment.
   If the file does not exist when the first secret is saved, it is created
   with the user's own public key.
4. **One encrypted file per environment:** `environments/dev.toml` marks a
   variable as secret (`secret = true`, no value); `secrets/dev.age` holds
   the values of all secrets of that environment (ASCII-armored age, inside a
   small versioned TOML document). The file names match by stem.
   Secrets of the collection, its folders and requests, and the login of the
   import source, share `secrets/.collection.age` (added 2026-12-30): they
   belong to no environment, and one file per folder or request would scatter
   encrypted files. Entries are named after the item's id, so renaming and
   moving keeps them.
5. **The UI never receives secret values.** It shows them masked; entering a
   new value replaces the old one, an empty field keeps it. So secrets do not
   pass through the web view, its memory or its logs. A pasted private key does
   pass through it once, like a newly typed secret; choosing a file avoids that.
6. **Re-encryption** happens whenever secret values change, for the current
   recipients. Unchanged secrets are not rewritten (age output differs on
   every run, which would make noise in git).
7. **Not decryptable** (no matching key): plain variables keep working; using
   a secret stops the request with an error that says why. Changing secrets
   is refused until the user can decrypt them.

## Consequences

- Recipients are managed in the app (key button next to the environment
  picker): it shows the user's own public key to pass on, and saving a
  changed list re-encrypts the secrets of every environment. This happens
  all or nothing: if the user cannot decrypt one environment's secrets,
  nothing changes. Comments in `.age-recipients` survive.
- Renaming a secret variable needs its value entered again (values are
  matched by name).
- `cdog_secrets` implements the `SecretVault` port of `cdog_app`; tests use a
  fake vault.
