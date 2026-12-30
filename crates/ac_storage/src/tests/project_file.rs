use std::fs;

use super::*;

const ID_LINE: &str = "id = \"0193a8f2-7c1e-7b40-9d3a-5f2c8e1b4a70\"";

fn write(root: &Path, rest: &str) {
    fs::create_dir_all(root).unwrap();
    let text = format!("format = \"api-client/project\"\nversion = 1\n{rest}");
    fs::write(root.join(PROJECT_FILE), text).unwrap();
}

fn text(root: &Path) -> String {
    fs::read_to_string(root.join(PROJECT_FILE)).unwrap()
}

#[test]
fn a_new_project_is_empty_and_can_be_read_again() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("work");
    let project = create_project(&root, "Work").unwrap();
    assert_eq!(project.name, "Work");
    assert_eq!(project.collections, Vec::<PathBuf>::new());
    assert!(!project.read_only);
    assert_eq!(load_project(&root).unwrap(), project);
    assert!(matches!(
        create_project(&root, "Again"),
        Err(StorageError::ProjectExists { .. })
    ));
}

#[test]
fn collections_are_written_relative_one_per_line() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("work");
    create_project(&root, "Work").unwrap();
    let inside = root.join("apis").join("shop");
    let beside = dir.path().join("billing");
    change_project(&root, &ProjectChange::Add(inside.clone())).unwrap();
    let project = change_project(&root, &ProjectChange::Add(beside.clone())).unwrap();
    assert_eq!(project.collections, [inside.clone(), beside.clone()]);
    assert!(
        text(&root).contains("collections = [\n    \"apis/shop\",\n    \"../billing\",\n]"),
        "{}",
        text(&root)
    );

    // Adding it again changes nothing, whatever way the path takes.
    let detour = root.join("..").join("billing");
    let project = change_project(&root, &ProjectChange::Add(detour)).unwrap();
    assert_eq!(project.collections.len(), 2);

    change_project(&root, &ProjectChange::Remove(inside)).unwrap();
    let project = change_project(&root, &ProjectChange::Remove(beside)).unwrap();
    assert_eq!(project.collections, Vec::<PathBuf>::new());
    assert!(text(&root).contains("collections = []"));
}

#[test]
fn a_collection_can_be_in_the_folder_of_the_project() {
    let dir = tempfile::tempdir().unwrap();
    create_project(dir.path(), "Work").unwrap();
    let change = ProjectChange::Add(dir.path().to_owned());
    let project = change_project(dir.path(), &change).unwrap();
    assert_eq!(project.collections, [clean(dir.path())]);
    assert!(text(dir.path()).contains("\".\""));
}

#[test]
fn a_project_file_is_no_request_of_a_collection_in_its_folder() {
    use ac_domain::collection::Request;

    let dir = tempfile::tempdir().unwrap();
    crate::create::create_collection(dir.path(), "Shop").unwrap();
    create_project(dir.path(), "Work").unwrap();
    let loaded = crate::load::load_collection(dir.path()).unwrap();
    assert!(loaded.problems.is_empty() && loaded.collection.items.is_empty());

    // A request of this name is one.
    fs::remove_file(dir.path().join(PROJECT_FILE)).unwrap();
    let request = Request::new("Project");
    let file = crate::create::create_request(dir.path(), &request).unwrap();
    assert_eq!(file, dir.path().join(PROJECT_FILE));
    let loaded = crate::load::load_collection(dir.path()).unwrap();
    assert_eq!(loaded.collection.items.len(), 1);
}

#[test]
fn comments_and_unknown_keys_survive_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let rest = format!(
        "{ID_LINE}\nname = \"Work\" # ours\nowner = \"team\"\ncollections = [\n    # first\n    \"a\",\n]\n"
    );
    write(dir.path(), &rest);
    change_project(dir.path(), &ProjectChange::Rename("Play".into())).unwrap();
    let add = ProjectChange::Add(dir.path().join("b"));
    let project = change_project(dir.path(), &add).unwrap();
    assert_eq!(project.name, "Play");
    let text = text(dir.path());
    for kept in [
        "# ours",
        "owner = \"team\"",
        "# first\n    \"a\",\n    \"b\",\n]",
    ] {
        assert!(text.contains(kept), "{kept} missing in\n{text}");
    }
}

#[test]
fn a_project_from_a_newer_version_is_only_read() {
    let dir = tempfile::tempdir().unwrap();
    let newer = format!("format = \"api-client/project\"\nversion = 99\n{ID_LINE}\nname = \"N\"\n");
    fs::write(dir.path().join(PROJECT_FILE), &newer).unwrap();
    assert!(load_project(dir.path()).unwrap().read_only);
    assert!(matches!(
        change_project(dir.path(), &ProjectChange::Rename("x".into())),
        Err(StorageError::ReadOnly { version: 99, .. })
    ));
    assert_eq!(text(dir.path()), newer);
}

#[test]
fn damaged_projects_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        load_project(dir.path()),
        Err(StorageError::NotAProject { .. })
    ));
    for rest in [
        "name = \"no id\"\n".to_owned(),
        format!("{ID_LINE}\n"),
        format!("{ID_LINE}\nname = \"x\"\ncollections = \"a\"\n"),
        format!("{ID_LINE}\nname = \"x\"\ncollections = [1]\n"),
    ] {
        write(dir.path(), &rest);
        let result = load_project(dir.path());
        assert!(
            matches!(result, Err(StorageError::Invalid { .. })),
            "{rest}"
        );
    }
}

#[cfg(windows)]
#[test]
fn paths_on_windows_ignore_case_but_not_the_drive() {
    assert_eq!(
        relative(Path::new(r"C:\Work"), Path::new(r"c:\work\Shop")).as_deref(),
        Some("Shop")
    );
    assert_eq!(relative(Path::new(r"C:\Work"), Path::new(r"D:\Shop")), None);

    let dir = tempfile::tempdir().unwrap();
    create_project(dir.path(), "Work").unwrap();
    let change = ProjectChange::Add(PathBuf::from(r"\\server\share\shop"));
    assert!(matches!(
        change_project(dir.path(), &change),
        Err(StorageError::NoRelativePath { .. })
    ));
}
