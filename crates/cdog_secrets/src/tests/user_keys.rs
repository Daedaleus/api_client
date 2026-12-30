//! Listing, importing, choosing and removing the user's keys.

use std::path::{Path, PathBuf};

use age::secrecy::{ExposeSecret, SecretString};
use age::x25519;
use cdog_app::ports::{KeyOrigin, KeySource, SecretError, SecretValues, SecretVault};

use super::{AgeVault, KeyConfig};

const PASSPHRASE: &str = "open sesame";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/tests/fixtures")
        .join(name)
}

fn text_of(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).unwrap()
}

/// The public key without its comment.
fn public_of(name: &str) -> String {
    let text = text_of(&format!("{name}.pub"));
    let words: Vec<&str> = text.split_whitespace().take(2).collect();
    words.join(" ")
}

struct Home {
    dir: tempfile::TempDir,
    vault: AgeVault,
}

impl Home {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let vault = AgeVault::new(KeyConfig {
            identity_file: dir.path().join("config").join("identity.txt"),
            ci_identity: None,
            ssh_dir: None,
        });
        Self { dir, vault }
    }

    fn paste(&self, text: &str, passphrase: Option<&str>) -> Result<(), SecretError> {
        self.vault.import_key(KeySource::Text(text), passphrase)
    }

    fn keys(&self) -> Vec<(String, KeyOrigin)> {
        let keys = self.vault.keys().unwrap();
        keys.into_iter()
            .map(|key| (key.public, key.origin))
            .collect()
    }

    fn identity_file(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("config/identity.txt")).unwrap()
    }
}

fn values() -> SecretValues {
    SecretValues::from([("token".to_owned(), "s3cr3t".to_owned())])
}

/// Secrets a team member encrypted for this public key only.
fn sealed_for(public: &str) -> Vec<u8> {
    Home::new()
        .vault
        .encrypt(&values(), &[public.to_owned()])
        .unwrap()
}

fn age_key() -> (String, String) {
    let key = x25519::Identity::generate();
    (
        key.to_string().expose_secret().to_owned(),
        key.to_public().to_string(),
    )
}

#[test]
fn listing_creates_no_key_and_the_first_age_key_becomes_the_own_one() {
    let home = Home::new();
    assert_eq!(home.keys(), []);
    assert!(!home.dir.path().join("config").exists());

    let (first, first_public) = age_key();
    home.paste(&format!("# created: today\r\n  {first}\r\n"), None)
        .unwrap();
    assert_eq!(home.vault.own_recipient().unwrap(), first_public);
    assert_eq!(
        home.vault.decrypt(&sealed_for(&first_public)).unwrap(),
        values()
    );
}

#[test]
fn further_age_keys_decrypt_and_can_become_the_own_one() {
    let home = Home::new();
    let own = home.vault.own_recipient().unwrap();
    let (private, public) = age_key();
    home.paste(&private, None).unwrap();
    home.paste(&private, None).unwrap();
    assert_eq!(
        home.keys(),
        [
            (own.clone(), KeyOrigin::Own),
            (public.clone(), KeyOrigin::ImportedAge),
        ]
    );
    assert_eq!(home.vault.decrypt(&sealed_for(&public)).unwrap(), values());

    home.vault.use_as_own_key(&public).unwrap();
    assert_eq!(home.vault.own_recipient().unwrap(), public);
    // The former key still decrypts.
    assert_eq!(home.vault.decrypt(&sealed_for(&own)).unwrap(), values());
    let file = home.identity_file();
    assert_eq!(file.matches("Never share").count(), 1, "{file}");
    assert_eq!(file.matches("# public key").count(), 2, "{file}");

    assert_eq!(home.vault.remove_key(&public), Err(SecretError::NoSuchKey));
    home.vault.remove_key(&own).unwrap();
    assert_eq!(home.keys(), [(public, KeyOrigin::Own)]);
    assert_eq!(
        home.vault.decrypt(&sealed_for(&own)),
        Err(SecretError::NoKey)
    );
    assert_eq!(home.vault.use_as_own_key(&own), Err(SecretError::NoSuchKey));
}

#[test]
fn other_lines_of_the_key_file_stay() {
    let home = Home::new();
    let (first, first_public) = age_key();
    let (second, second_public) = age_key();
    let file = home.dir.path().join("config/identity.txt");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, format!("# mine\n{first}")).unwrap();
    home.paste(&second, None).unwrap();
    assert!(home.identity_file().starts_with("# mine\n"));
    home.vault.use_as_own_key(&second_public).unwrap();
    assert!(home.identity_file().contains("# mine\n"));
    assert_eq!(home.keys()[1].0, first_public);
}

#[test]
fn a_key_file_with_a_passphrase_is_opened() {
    let (private, public) = age_key();
    let mut recipient = age::scrypt::Recipient::new(SecretString::from(PASSPHRASE.to_owned()));
    recipient.set_work_factor(2);
    let binary = age::encrypt(&recipient, private.as_bytes()).unwrap();
    let armored = age::encrypt_and_armor(&recipient, private.as_bytes()).unwrap();

    let home = Home::new();
    let file = home.dir.path().join("key.age");
    std::fs::write(&file, binary).unwrap();
    let import = |passphrase| home.vault.import_key(KeySource::File(&file), passphrase);
    assert_eq!(import(None), Err(SecretError::PassphraseNeeded));
    assert_eq!(import(Some("wrong")), Err(SecretError::WrongPassphrase));
    import(Some(PASSPHRASE)).unwrap();
    home.paste(&armored, Some(PASSPHRASE)).unwrap();
    assert_eq!(home.keys(), [(public, KeyOrigin::Own)]);
}

#[test]
fn ssh_keys_decrypt_what_was_encrypted_for_them() {
    for name in ["plain", "rsa"] {
        let home = Home::new();
        home.vault
            .import_key(KeySource::File(&fixture(name)), None)
            .unwrap();
        let public = public_of(name);
        assert_eq!(home.keys(), [(public.clone(), KeyOrigin::ImportedSsh)]);
        assert_eq!(home.vault.decrypt(&sealed_for(&public)).unwrap(), values());
        home.vault.remove_key(&public).unwrap();
        assert_eq!(home.keys(), []);
    }
}

#[test]
fn a_protected_ssh_key_needs_its_passphrase_once() {
    let home = Home::new();
    let text = text_of("locked").replace('\n', "\r\n  ");
    assert_eq!(home.paste(&text, None), Err(SecretError::PassphraseNeeded));
    assert_eq!(
        home.paste(&text, Some("wrong")),
        Err(SecretError::WrongPassphrase)
    );
    assert_eq!(home.keys(), []);
    home.paste(&text, Some(PASSPHRASE)).unwrap();
    let public = public_of("locked");
    let sealed = sealed_for(&public);
    assert_eq!(home.vault.decrypt(&sealed).unwrap(), values());

    // The passphrase is stored, but not readable.
    let folder = home.dir.path().join("config/keys");
    for entry in std::fs::read_dir(&folder).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(!text.contains(PASSPHRASE));
    }

    // It survives another own key and the removal of the former one.
    let own = home.vault.own_recipient().unwrap();
    let (private, other) = age_key();
    home.paste(&private, None).unwrap();
    home.vault.use_as_own_key(&other).unwrap();
    home.vault.remove_key(&own).unwrap();
    assert_eq!(home.vault.decrypt(&sealed).unwrap(), values());

    home.vault.remove_key(&public).unwrap();
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
}

#[test]
fn keys_found_elsewhere_are_listed_but_not_removed() {
    let home = Home::new();
    let ssh = home.dir.path().join("ssh");
    std::fs::create_dir_all(&ssh).unwrap();
    std::fs::copy(fixture("plain"), ssh.join("id_ed25519")).unwrap();
    // Protected keys there are only used once imported.
    std::fs::copy(fixture("locked"), ssh.join("id_rsa")).unwrap();
    let (ci, ci_public) = age_key();
    let vault = AgeVault::new(KeyConfig {
        identity_file: home.dir.path().join("config/identity.txt"),
        ci_identity: Some(ci),
        ssh_dir: Some(ssh),
    });
    let keys = vault.keys().unwrap();
    let origins: Vec<_> = keys.iter().map(|key| (&*key.public, key.origin)).collect();
    let public = public_of("plain");
    assert_eq!(
        origins,
        [
            (&*ci_public, KeyOrigin::Variable),
            (&*public, KeyOrigin::SshFolder),
        ]
    );
    for public in [&ci_public, &public] {
        assert_eq!(vault.remove_key(public), Err(SecretError::NoSuchKey));
    }
}

#[test]
fn says_why_something_is_no_usable_key() {
    let home = Home::new();
    for nothing in ["", "hello", "AGE-SECRET-KEY-broken"] {
        assert_eq!(
            home.paste(nothing, None),
            Err(SecretError::NotAPrivateKey),
            "{nothing}"
        );
    }
    let public = text_of("plain.pub");
    for public in [&public, "age1qyq"] {
        assert_eq!(home.paste(public, None), Err(SecretError::PublicKeyOnly));
    }
    for name in ["ecdsa", "oldpem"] {
        let result = home.paste(&text_of(name), Some(PASSPHRASE));
        assert!(
            matches!(result, Err(SecretError::UnsupportedKey(_))),
            "{name}: {result:?}"
        );
    }
    // Encrypted, but for a key instead of with a passphrase.
    let sealed = String::from_utf8(sealed_for(&age_key().1)).unwrap();
    assert_eq!(
        home.paste(&sealed, Some(PASSPHRASE)),
        Err(SecretError::NotAPrivateKey)
    );

    let import = |file: &Path| home.vault.import_key(KeySource::File(file), None);
    assert!(matches!(
        import(Path::new("missing.txt")),
        Err(SecretError::Key(_))
    ));
    let big = home.dir.path().join("big");
    std::fs::write(&big, vec![0xff; 300 * 1024]).unwrap();
    assert_eq!(import(&big), Err(SecretError::NotAPrivateKey));
    std::fs::write(&big, [0xff, 0xfe]).unwrap();
    assert_eq!(import(&big), Err(SecretError::NotAPrivateKey));
    assert_eq!(home.keys(), []);
}
