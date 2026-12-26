use super::*;
use crate::load::load_collection;

/// A collection with files in its `flows` folder.
fn collection(files: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    crate::create::create_collection(dir.path(), "Shop").unwrap();
    std::fs::create_dir(dir.path().join(FLOWS_FOLDER)).unwrap();
    for file in files {
        std::fs::write(dir.path().join(FLOWS_FOLDER).join(file), "").unwrap();
    }
    dir
}

#[test]
fn flows_are_listed_by_name_and_not_in_the_tree() {
    let dir = collection(&[
        "order.flow.ts",
        "Login.flow.ts",
        "helper.ts",
        ".x.flow.ts",
        ".flow.ts",
    ]);
    let loaded = load_collection(dir.path()).unwrap();
    let names: Vec<_> = loaded.flows.iter().map(|flow| flow.name.as_str()).collect();
    assert_eq!(names, ["Login", "order"]);
    assert!(loaded.flows[1].path.ends_with("flows/order.flow.ts"));
    assert_eq!(loaded.collection.items, []);
    assert_eq!(loaded.problems.len(), 0);
}

#[test]
fn a_collection_without_flows_has_none() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(list_flows(dir.path()).unwrap(), []);
}

/// Nothing may vanish from collections made before flows existed.
#[test]
fn a_folder_of_requests_named_flows_stays_in_the_tree() {
    let dir = collection(&["order.flow.ts", "folder.toml"]);
    let settings = dir.path().join(FLOWS_FOLDER).join("folder.toml");
    std::fs::write(
        settings,
        "format = \"api-client/folder\"\nversion = 1\nname = \"Flows\"\n",
    )
    .unwrap();
    let loaded = load_collection(dir.path()).unwrap();
    assert_eq!(loaded.collection.items.len(), 1);
    assert_eq!(loaded.flows.len(), 1);
}

#[test]
fn a_new_folder_does_not_take_the_name() {
    let dir = tempfile::tempdir().unwrap();
    crate::create::create_collection(dir.path(), "Shop").unwrap();
    let (path, _) = crate::create::create_folder(dir.path(), "Flows").unwrap();
    assert!(path.ends_with("flows-folder"));
}

#[test]
fn created_flows_get_a_free_file_name_and_can_be_removed() {
    let dir = tempfile::tempdir().unwrap();
    crate::create::create_collection(dir.path(), "Shop").unwrap();
    let create = |source: &str| create_flow(dir.path(), "Neue Bestellung/Ä", source).unwrap();
    assert_eq!(create("a"), "neue-bestellung-ae");
    assert_eq!(create("b"), "neue-bestellung-ae-2");
    let flows = list_flows(dir.path()).unwrap();
    assert_eq!(std::fs::read_to_string(&flows[1].path).unwrap(), "b");
    crate::remove::remove_item(&flows[0].path, |path| std::fs::remove_file(path)).unwrap();
    assert_eq!(list_flows(dir.path()).unwrap().len(), 1);
}
