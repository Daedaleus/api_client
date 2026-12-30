use ac_domain::collection::Item;

use super::*;
use crate::test_support::{read, request, shop_api, tree_names};

/// Tests must not fill the real trash: discarded items are renamed to the
/// hidden `.trashed-<name>` next to them (hidden entries are not loaded).
fn rename_aside(path: &Path) -> std::io::Result<()> {
    let name = path.file_name().unwrap().to_string_lossy();
    std::fs::rename(path, path.with_file_name(format!(".trashed-{name}")))
}

fn store() -> FileStore {
    FileStore::with_discard(rename_aside)
}

#[test]
fn the_port_reads_and_changes_collection_files() {
    let (_temp, root) = shop_api();
    let store = store();
    let opened = store.open(&root).unwrap();
    assert_eq!(opened.problems.len(), 2);
    assert_eq!(opened.problems[0].kind, StoreErrorKind::Damaged);
    let health = request(&opened.collection, "Health").clone();
    let location = &opened.locations[&health.id];
    assert_eq!(location.path, root.join("health.toml"));
    assert!(!location.read_only);

    let renamed = Request {
        name: "Ping".into(),
        ..health
    };
    store.save_request(&location.path, &renamed).unwrap();
    store
        .create_request(&root, &Request::new("Status"))
        .unwrap();
    let (orders, folder) = store.create_folder(&root, "Orders").unwrap();
    assert_eq!(orders, root.join("orders"));
    store
        .rename_folder(&orders, folder, "Orders and payments")
        .unwrap();
    // Moved to the top of the collection.
    store.move_item(&orders, &root, 0).unwrap();
    store.remove(&root.join("auth")).unwrap();
    assert!(root.join(".trashed-auth").is_dir());

    let reopened = store.open(&root).unwrap();
    assert_eq!(
        tree_names(&reopened.collection.items),
        ["Orders and payments/", "Products/", "Ping", "Status"]
    );
    assert!(matches!(
        reopened.collection.find(folder),
        Some(Item::Folder(_))
    ));
}

#[test]
fn environments_go_through_the_port() {
    let (_temp, root) = shop_api();
    let store = store();
    let opened = store.open(&root).unwrap();
    let mut dev = opened.environments[0].clone();
    dev.name = "Development".into();
    store
        .save_environment(&opened.locations[&dev.id].path, &dev)
        .unwrap();
    store
        .create_environment(&root, &Environment::new("Staging"))
        .unwrap();

    let reopened = store.open(&root).unwrap();
    let names: Vec<_> = reopened
        .environments
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, ["Development", "Staging"]);

    let dev_file = &reopened.locations[&dev.id].path;
    assert_eq!(
        store
            .read_secrets(SecretsOf::Environment(dev_file))
            .unwrap(),
        None
    );
    store
        .write_secrets(SecretsOf::Environment(dev_file), Some(b"armored"))
        .unwrap();
    assert_eq!(
        store
            .read_secrets(SecretsOf::Environment(dev_file))
            .unwrap()
            .as_deref(),
        Some(&b"armored"[..])
    );
    store
        .write_secrets(SecretsOf::Environment(dev_file), None)
        .unwrap();
    assert_eq!(
        store
            .read_secrets(SecretsOf::Environment(dev_file))
            .unwrap(),
        None
    );
    assert!(root.join("secrets").join(".trashed-dev.age").is_file());
    store
        .write_secrets(SecretsOf::Environment(dev_file), None)
        .unwrap();

    // Removing an environment discards its secrets too.
    store
        .write_secrets(SecretsOf::Environment(dev_file), Some(b"armored"))
        .unwrap();
    store.remove(dev_file).unwrap();
    assert_eq!(store.open(&root).unwrap().environments.len(), 1);
    assert!(!root.join("secrets").join("dev.age").exists());

    assert_eq!(store.recipients(&root).unwrap(), Vec::<String>::new());
    store.write_recipients(&root, &["age1me".into()]).unwrap();
    assert_eq!(store.recipients(&root).unwrap(), ["age1me"]);
    std::fs::create_dir_all(root.join("dir").join(".age-recipients")).unwrap();
    assert!(
        store
            .write_recipients(&root.join("dir"), &["age1me".into()])
            .is_err()
    );

    let error = store
        .create_environment(&root.join("health.toml"), &Environment::new("x"))
        .unwrap_err();
    assert_eq!(error.kind, StoreErrorKind::Io);
    let error = store
        .save_environment(&root.join("products").join("broken.toml"), &dev)
        .unwrap_err();
    assert_eq!(error.kind, StoreErrorKind::Damaged);
}

#[test]
fn collections_are_created_through_the_port() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("new");
    let opened = store().create_collection(&root, "New").unwrap();
    assert_eq!(opened.collection.name, "New");
    assert_eq!(opened.locations[&opened.collection.id].path, root);
    let error = store().create_collection(&root, "Again").unwrap_err();
    assert_eq!(error.kind, StoreErrorKind::AlreadyExists);
}

#[test]
fn storage_errors_map_to_port_errors() {
    let (_temp, root) = shop_api();
    let store = store();

    let error = store.open(&root.join("products")).unwrap_err();
    assert_eq!(error.kind, StoreErrorKind::NotACollection);
    assert_eq!(error.path, root.join("products"));

    let newer = root.join("products").join("newer.toml");
    let error = store.save_request(&newer, &Request::new("x")).unwrap_err();
    assert_eq!(error.kind, StoreErrorKind::ReadOnly);
    assert!(error.detail.contains("version 2"), "{error}");

    let broken = root.join("products").join("broken.toml");
    let error = store.save_request(&broken, &Request::new("x")).unwrap_err();
    assert_eq!(error.kind, StoreErrorKind::Damaged);

    let wrong = root.join("products").join("wrong.toml");
    let error = store.save_request(&wrong, &Request::new("x")).unwrap_err();
    assert!(error.detail.contains("expected format"), "{error}");

    std::fs::write(
        root.join("bad.toml"),
        "format = \"api-client/request\"\nversion = 1\nname = 1\n",
    )
    .unwrap();
    let error = store
        .save_request(&root.join("bad.toml"), &Request::new("x"))
        .unwrap_err();
    assert_eq!(error.detail, "name: must be a string");

    let error = store.remove(&root.join("missing.toml")).unwrap_err();
    assert_eq!(error.kind, StoreErrorKind::Io);
    assert_eq!(read(&root.join("collection.toml")).lines().count(), 6);
}

#[test]
fn the_default_store_uses_the_system_trash() {
    // Only checks the wiring; moving files to the real trash is not tested.
    let store = FileStore::new();
    assert!(std::ptr::fn_addr_eq(
        store.discard,
        move_to_trash as Discard
    ));
}

#[test]
fn imports_read_text_files_and_write_new_collections() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("export.json");
    std::fs::write(&file, "{\"info\": {}}").unwrap();
    let store = store();
    assert_eq!(store.read_text(&file).unwrap(), "{\"info\": {}}");
    let error = store
        .read_text(&temp.path().join("missing.json"))
        .unwrap_err();
    assert_eq!(error.kind, StoreErrorKind::Io);

    // Exports replace the picked file; a missing folder is an error.
    store.write_file(&file, b"exported").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "exported");
    let error = store
        .write_file(&temp.path().join("missing").join("x.json"), b"x")
        .unwrap_err();
    assert_eq!(error.kind, StoreErrorKind::Io);

    // Files that go along with an export never replace an existing one.
    let example = temp.path().join(".env.example");
    assert!(store.write_new_file(&example, b"TOKEN=\n").unwrap());
    assert!(!store.write_new_file(&example, b"other").unwrap());
    assert_eq!(std::fs::read_to_string(&example).unwrap(), "TOKEN=\n");
    let error = store
        .write_new_file(&temp.path().join("missing").join(".env.example"), b"x")
        .unwrap_err();
    assert_eq!(error.kind, StoreErrorKind::Io);

    let mut collection = store
        .create_collection(&temp.path().join("source"), "Source")
        .unwrap()
        .collection;
    collection.items.push(Item::Request(Request::new("Ping")));
    let root = temp.path().join("imported");
    let opened = store.import_collection(&root, &collection, &[]).unwrap();
    assert_eq!(opened.collection.items.len(), 1);
    let error = store
        .import_collection(&root, &collection, &[])
        .unwrap_err();
    assert_eq!(error.kind, StoreErrorKind::AlreadyExists);
}

#[test]
fn folder_trees_are_read_through_the_port() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("a.bru"), "a").unwrap();
    let files = store().read_tree(temp.path(), &["bru"]).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "a.bru");
    let error = store()
        .read_tree(&temp.path().join("nope"), &["bru"])
        .unwrap_err();
    assert_eq!(error.kind, StoreErrorKind::Io);
}
