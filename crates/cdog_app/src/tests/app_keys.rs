use crate::command::{Command, CommandAck, Query, QueryResult};
use crate::error::AppError;
use crate::ports::{KeyOrigin, SecretError, SecretVault, UserKey};
use crate::test_support::Fixture;
use crate::testing::FakeVault;
use crate::view::{ClientCertificateView, KeyDraft, KeyInput, SettingsView};

fn pasted(text: &str, passphrase: Option<&str>) -> Command {
    Command::ImportKey {
        key: KeyDraft {
            key: KeyInput::Text { text: text.into() },
            passphrase: passphrase.map(Into::into),
        },
    }
}

fn listed(fixture: &Fixture) -> Vec<(String, KeyOrigin)> {
    let QueryResult::Keys { keys } = fixture.app.query(Query::Keys).unwrap() else {
        panic!("expected keys");
    };
    by_origin(keys)
}

fn by_origin(keys: Vec<UserKey>) -> Vec<(String, KeyOrigin)> {
    keys.into_iter()
        .map(|key| (key.public, key.origin))
        .collect()
}

#[tokio::test]
async fn keys_are_added_chosen_and_removed() {
    let fixture = Fixture::new();
    let own = (FakeVault::OWN_KEY.to_owned(), KeyOrigin::Own);
    assert_eq!(listed(&fixture), std::slice::from_ref(&own));

    let ack = fixture.app.execute(pasted("private:age1team", None));
    let CommandAck::KeysChanged { keys } = ack.unwrap() else {
        panic!("expected the keys");
    };
    let team = ("age1team".to_owned(), KeyOrigin::ImportedAge);
    assert_eq!(by_origin(keys), [own.clone(), team]);

    let public = || "age1team".to_owned();
    fixture.run(Command::UseKey { public: public() });
    assert_eq!(listed(&fixture)[0], (public(), KeyOrigin::Own));
    assert_eq!(
        fixture.app.execute(Command::RemoveKey { public: public() }),
        Err(AppError::Secret(SecretError::NoSuchKey)),
    );
    fixture.run(Command::RemoveKey { public: own.0 });
    assert_eq!(listed(&fixture), [(public(), KeyOrigin::Own)]);
}

#[tokio::test]
async fn an_empty_passphrase_is_none() {
    let fixture = Fixture::new();
    for passphrase in [None, Some("")] {
        assert_eq!(
            fixture
                .app
                .execute(pasted("private:age1protected", passphrase)),
            Err(AppError::Secret(SecretError::PassphraseNeeded)),
        );
    }
    fixture.run(pasted("private:age1protected", Some("open")));
    assert_eq!(listed(&fixture).len(), 2);
}

#[tokio::test]
async fn a_key_is_read_from_a_file() {
    let fixture = Fixture::new();
    fixture.run(Command::ImportKey {
        key: KeyDraft {
            key: KeyInput::File {
                path: "private:age1file".into(),
            },
            passphrase: None,
        },
    });
    assert_eq!(listed(&fixture)[1].0, "age1file");
}

#[test]
fn a_private_key_never_shows_in_debug_output() {
    let command = pasted("private:age1me", Some("hunter2"));
    let debug = format!("{command:?}");
    assert!(!debug.contains("age1me") && !debug.contains("hunter2"));
}

#[tokio::test]
async fn saved_passphrases_survive_removing_the_former_own_key() {
    let fixture = Fixture::new();
    fixture.run(Command::SaveSettings {
        settings: SettingsView {
            client_certificates: vec![ClientCertificateView {
                host: "api.internal".into(),
                certificate: "me.p12".into(),
                key: String::new(),
                encrypted_passphrase: None,
                new_passphrase: Some("hunter2".into()),
            }],
            ..SettingsView::default()
        },
    });
    fixture.run(pasted("private:age1new", None));
    fixture.run(Command::UseKey {
        public: "age1new".into(),
    });
    fixture.run(Command::RemoveKey {
        public: FakeVault::OWN_KEY.into(),
    });
    fixture.app.apply_saved_settings().unwrap();
    let identities = fixture.http.identities();
    assert_eq!(identities[0].passphrase.as_deref(), Some("hunter2"));
}

#[test]
fn a_shared_vault_passes_everything_on() {
    let vault = std::sync::Arc::new(FakeVault::default());
    let source = crate::ports::KeySource::Text("private:age1x");
    SecretVault::import_key(&vault, source, None).unwrap();
    SecretVault::use_as_own_key(&vault, "age1x").unwrap();
    SecretVault::remove_key(&vault, FakeVault::OWN_KEY).unwrap();
    assert_eq!(SecretVault::keys(&vault).unwrap().len(), 1);
}
