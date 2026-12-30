# Secrets explained

[Deutsch](../de/manual/secrets.md)

How to keep passwords, tokens and API keys in a collection that lies in git –
without anyone being able to read them who should not. No knowledge of
encryption needed.

## In short

1. Tick **Secret** next to a variable. Its value is stored encrypted from then
   on.
2. Commit the collection as usual, including the folder `secrets`.
3. Everybody who shall read the secrets sends you their **public key** once;
   you add it under *Secret recipients*.

There is no password to agree on and no server that stores anything.

## The idea: a padlock and its key

CDog encrypts with [age](https://age-encryption.org/), a small, open tool for
exactly this. (You need not install it; it is built into the app.) Everybody has
a pair of keys, which the app creates for you when you store your first secret:

| | Public key | Private key |
|---|---|---|
| Think of it as | an open padlock | the key to that padlock |
| It can | lock (encrypt) | open (decrypt) |
| Looks like | `age1qyq…` | `AGE-SECRET-KEY-1…` |
| Who may have it | everybody – mail it, chat it, commit it | **only you** |
| Where it is | in `.age-recipients` in the collection | in the app's configuration folder on your computer |

A secret is locked with the padlocks of all recipients at once. Any one of their
keys opens it. Whoever only has the files from git has padlocks but no key, and
sees nothing but a jumble of characters.

## Sharing secrets with a colleague

Say Anna has a collection with secrets and Ben is to use them.

1. **Ben** opens the collection, then *Environment* → *Change recipients …*, and
   copies *Your public key*. He sends it to Anna; this may be an ordinary chat
   message.
2. **Anna** opens the same dialog, adds Ben's key and saves. The app encrypts all
   secrets of the collection again, now for both.
3. **Anna** commits and pushes `.age-recipients` and the folder `secrets`.
4. **Ben** pulls – and can send requests with the secrets.

Ben cannot add himself: only somebody who can read the secrets can encrypt them
for others.

## Using keys you already have

Your team already has SSH keys or age keys? Then nobody needs a new one. *Manage
keys …* in the settings, or in the recipients dialog, shows your keys and adds
further ones:

1. Choose the file with your **private** key, or paste its text.
2. If it is protected, enter its passphrase. The app keeps it, encrypted, on this
   computer, so you enter it only once.
3. Give the public key from the list to whoever manages the secrets.

| Kind | Works |
|---|---|
| age | `AGE-SECRET-KEY-1…`, also in a file protected with `age --passphrase` |
| SSH | `ed25519` and RSA in the OpenSSH format, with or without a passphrase; RSA also as an unencrypted `BEGIN RSA PRIVATE KEY` |
| Not | ECDSA and hardware keys (`sk-…`), PuTTY files (`.ppk`; export them as OpenSSH) |

One age key is **your own**: new secrets are encrypted for it. If you had none, the
first age key you add becomes it; with *Use as own* you choose another. The former
one stays and still opens old secrets. That way you use the same key on a second
computer.

The app stores a copy of an added key next to `identity.txt`, SSH keys in the
folder `keys`; the original file is not changed. *Remove key* deletes only this
copy. `clidog` uses the same keys.

## Secrets in CI

A pipeline is a colleague without a computer: it gets a key pair of its own.

1. Create one with the age tool: `age-keygen -o ci-key.txt`. The file contains
   the private key, and the public key as a comment.
2. Add the public key as a recipient and commit, as above.
3. Store the content of `ci-key.txt` as a protected variable of your CI system
   and hand it to the runner as `CDOG_IDENTITY`. Then delete the file.

More on the [command line runner](../cli.md).

## Good to know

- **Back up your private key.** It is the file `identity.txt` in the app's
  configuration folder. If it is gone, nobody can restore it; another recipient
  has to add your new key. If you were the only one, the values are lost and have
  to be typed in again.
- **When somebody leaves the team,** remove their key *and* change the passwords
  and tokens themselves. What they could read once is still in the git history,
  encrypted for their key.
- **A secret typed in as a plain variable first** is in the git history if it was
  committed. Marking it as a secret later does not remove it there: change the
  password.
- **SSH keys work too:** `ssh-ed25519 …` or `ssh-rsa …` can be a recipient. The
  app finds unencrypted keys in `~/.ssh` by itself; [add](#using-keys-you-already-have)
  all others.
- **What about SOPS?** SOPS is a tool that encrypts the values in configuration
  files, often with age as well. CDog does not need it and cannot read SOPS files,
  but you can use the same age key for both.

More about where secrets can be used: [Variables, environments and
secrets](environments.md#secrets).
