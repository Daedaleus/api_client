//! Files as released versions wrote them (`fixtures/released/<version>`).
//! They are never changed: every later version has to open them, and saving
//! must not lose anything. See `docs/compatibility.md`.

use std::path::{Path, PathBuf};

use cdog_app::ports::{HistoryStore, SettingsStore};
use cdog_app::settings::ProxySetting;
use cdog_domain::collection::{Item, Request};

use crate::load::{LoadedCollection, load_collection};
use crate::{FileHistory, FileSettings, access_file, environment_file, examples_file};
use crate::{request_file, schema_file};

/// A copy of what `version` wrote, to work on.
fn released(version: &str) -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/tests/fixtures/released")
        .join(version);
    copy(&source, temp.path());
    temp
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

fn requests(items: &[Item]) -> Vec<&Request> {
    let mut found = Vec::new();
    for item in items {
        match item {
            Item::Folder(folder) => found.extend(requests(&folder.items)),
            Item::Request(request) => found.push(request),
        }
    }
    found
}

/// The versions that wrote the example files, all with the same content.
const VERSIONS: [&str; 3] = ["0.5", "0.6", "0.8"];

/// The example collection, checked to be complete.
fn shop(root: &Path) -> LoadedCollection {
    let loaded = load_collection(root).unwrap();
    assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
    assert!(loaded.entries.values().all(|entry| !entry.read_only));
    assert_eq!(requests(&loaded.collection.items).len(), 6);
    assert_eq!(loaded.flows.len(), 1);
    let [customer, staging] = &loaded.environments[..] else {
        panic!("{:?}", loaded.environments);
    };
    assert_eq!(customer.parent, Some(staging.id));
    assert!(staging.color.is_some());
    loaded
}

#[test]
fn projects_of_every_version_open_and_survive_saving() {
    for version in VERSIONS {
        opens_and_survives_saving(&released(version));
    }
}

fn opens_and_survives_saving(temp: &tempfile::TempDir) {
    let project = crate::project_file::load_project(&temp.path().join("project")).unwrap();
    assert_eq!(project.name, "Tea");
    assert!(!project.read_only);
    let root: &PathBuf = &project.collections[0];
    let before = shop(root);

    for request in requests(&before.collection.items) {
        let path = &before.entries[&request.id].path;
        request_file::save_request(path, request).unwrap();
    }
    for environment in &before.environments {
        let path = &before.entries[&environment.id].path;
        environment_file::save_environment(path, environment).unwrap();
    }
    let after = shop(root);
    assert_eq!(after.collection, before.collection);
    assert_eq!(after.environments, before.environments);

    let examples = examples_file::read(&root.join("orders/create-order.toml")).unwrap();
    assert_eq!(examples[0].body, "{\"total\": 31.5}");
    let source = crate::import_source_file::read_import_source(root)
        .unwrap()
        .unwrap();
    assert_eq!(source.requests.len(), 1);
    assert!(before.entries.contains_key(&source.requests[0].id));
}

/// Since 0.8: what roles may do, and what a description says about responses.
#[test]
fn expected_statuses_and_documented_responses_survive_saving() {
    let temp = released("0.8");
    let root = temp.path().join("project/tea-shop");
    let text = |file: &str| std::fs::read_to_string(root.join(file)).unwrap();
    let files = [".access.toml", ".schema.json"];
    let before = files.map(text);

    let access = access_file::read_expected_access(&root).unwrap();
    assert_eq!(access.requests[0].statuses[1].status, 201);
    access_file::write_expected_access(&root, &access).unwrap();
    let contract = schema_file::read_contract(&root).unwrap().unwrap();
    let request = *contract.requests.keys().next().unwrap();
    let found = contract.check(request, 200, br#"[{"name": 1}]"#).unwrap();
    assert_eq!(found.len(), 2);
    schema_file::write_contract(&root, &contract).unwrap();

    assert_eq!(files.map(text), before);
}

#[test]
fn settings_and_history_of_every_version_are_read() {
    for version in VERSIONS {
        let temp = released(version);
        let app = temp.path().join("app");
        let settings = FileSettings::new(&app).load().unwrap();
        assert!(matches!(
            settings.network.proxy,
            ProxySetting::Manual { .. }
        ));
        assert_eq!(settings.network.client_certificates.len(), 2);
        assert_eq!(FileHistory::new(&app).entries().unwrap().len(), 1);
    }
}

#[test]
fn every_folder_of_example_files_is_checked() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures/released");
    let mut found: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    found.sort();
    assert_eq!(found, VERSIONS);
}
