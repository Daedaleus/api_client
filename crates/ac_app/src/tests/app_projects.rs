use tokio::runtime::Handle;

use super::*;
use crate::app::Ports;
use crate::command::Command;
use crate::ports::{DefaultSettings, NoAssist, NoCookieStore, NoHistory, StoreErrorKind};
use crate::testing::{FakeBrowserLogin, FakeHttpSender, FakeScriptRunner, FakeVault, MemoryStore};
use crate::text::keys;
use crate::view::ProjectView;

const ROOT: &str = "work";

#[tokio::test]
async fn projects_are_created_changed_and_opened() {
    let app = App::new(
        Ports {
            http: FakeHttpSender::default(),
            store: MemoryStore::new(),
            vault: FakeVault::default(),
            login: FakeBrowserLogin::new(),
            scripts: FakeScriptRunner::new(),
            assist: NoAssist,
            history: NoHistory,
            settings: DefaultSettings,
            cookies: Box::new(NoCookieStore),
        },
        Handle::current(),
    );
    let run = |command| match app.execute(command) {
        Ok(CommandAck::ProjectChanged { project }) => Ok(project),
        Ok(other) => panic!("unexpected answer {other:?}"),
        Err(error) => Err(error),
    };
    let path = || ROOT.to_owned();
    let open = || Command::OpenProject { path: path() };
    let create = |name: &str| Command::CreateProject {
        path: path(),
        name: name.into(),
    };

    let missing = run(open()).unwrap_err();
    assert_eq!(missing.user_text().key, keys::NOT_A_PROJECT);
    assert_eq!(run(create(" ")), Err(AppError::EmptyName));

    let expected = |name: &str, collections: &[&str]| ProjectView {
        root: path(),
        name: name.into(),
        collections: collections.iter().map(|&root| root.to_owned()).collect(),
        read_only: false,
    };
    assert_eq!(run(create(" Work ")), Ok(expected("Work", &[])));
    let name = "Play".to_owned();
    let rename = Command::RenameProject { path: path(), name };
    assert_eq!(run(rename), Ok(expected("Play", &[])));
    let collection = "shop".to_owned();
    let add = Command::AddToProject {
        path: path(),
        collection: collection.clone(),
    };
    assert_eq!(run(add), Ok(expected("Play", &["shop"])));
    assert_eq!(run(open()), Ok(expected("Play", &["shop"])));
    let remove = Command::RemoveFromProject {
        path: path(),
        collection,
    };
    assert_eq!(run(remove), Ok(expected("Play", &[])));
}

#[test]
fn problems_with_projects_have_their_own_texts() {
    for (kind, key) in [
        (StoreErrorKind::NotAProject, keys::NOT_A_PROJECT),
        (StoreErrorKind::ProjectExists, keys::PROJECT_EXISTS),
        (StoreErrorKind::OtherDrive, keys::OTHER_DRIVE),
    ] {
        let error = crate::ports::StoreError {
            kind,
            path: "x".into(),
            detail: String::new(),
        };
        assert_eq!(error.user_text().key, key);
    }
}
