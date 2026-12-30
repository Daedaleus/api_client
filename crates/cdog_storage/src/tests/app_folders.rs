use super::*;

const KEY: &str = "identity.txt";

fn with_key(base: &Path, app: &str, text: &str) {
    std::fs::create_dir_all(base.join(app)).unwrap();
    std::fs::write(base.join(app).join(KEY), text).unwrap();
}

fn key(base: &Path, app: &str) -> Option<String> {
    std::fs::read_to_string(base.join(app).join(KEY)).ok()
}

#[test]
fn folders_with_the_former_name_are_renamed_once() {
    let temp = tempfile::tempdir().unwrap();
    let bases = [temp.path().join("local"), temp.path().join("roaming")];
    // Nothing there yet, not even the base.
    adopt_legacy(&bases).unwrap();
    assert_eq!(in_use(&bases[1]), bases[1].join(APP_ID));

    with_key(&bases[1], LEGACY_APP_ID, "mine");
    assert_eq!(in_use(&bases[1]), bases[1].join(LEGACY_APP_ID));
    adopt_legacy(&bases).unwrap();
    assert_eq!(key(&bases[1], APP_ID).as_deref(), Some("mine"));
    assert!(!bases[1].join(LEGACY_APP_ID).exists());
    adopt_legacy(&bases).unwrap();
    assert_eq!(key(&bases[1], APP_ID).as_deref(), Some("mine"));
}

#[test]
fn a_current_folder_is_never_replaced() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().to_owned();
    with_key(&base, LEGACY_APP_ID, "old");
    with_key(&base, APP_ID, "new");
    adopt_legacy(std::slice::from_ref(&base)).unwrap();
    assert_eq!(key(&base, APP_ID).as_deref(), Some("new"));
    assert_eq!(key(&base, LEGACY_APP_ID).as_deref(), Some("old"));
    assert_eq!(in_use(&base), base.join(APP_ID));
}

#[test]
fn the_apps_folders_are_looked_for_where_the_system_keeps_them() {
    let config = config_base().unwrap();
    assert!(config.is_absolute());
    let bases = bases();
    assert_eq!(bases.len(), 2);
    assert_eq!(bases[1], config);
}

#[test]
fn an_empty_folder_does_not_hide_the_former_one() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().to_owned();
    with_key(&base, LEGACY_APP_ID, "mine");
    std::fs::create_dir(base.join(APP_ID)).unwrap();
    assert_eq!(in_use(&base), base.join(LEGACY_APP_ID));
    adopt_legacy(std::slice::from_ref(&base)).unwrap();
    assert_eq!(key(&base, APP_ID).as_deref(), Some("mine"));
}

/// As while the former version is running.
#[cfg(windows)]
#[test]
fn a_folder_in_use_is_left_as_it_is() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().to_owned();
    with_key(&base, LEGACY_APP_ID, "mine");
    let open = std::fs::File::open(base.join(LEGACY_APP_ID).join(KEY)).unwrap();
    let error = adopt_legacy(std::slice::from_ref(&base)).unwrap_err();
    assert!(matches!(error, StorageError::Io { .. }), "{error}");
    drop(open);
    adopt_legacy(std::slice::from_ref(&base)).unwrap();
    assert_eq!(key(&base, APP_ID).as_deref(), Some("mine"));
}
