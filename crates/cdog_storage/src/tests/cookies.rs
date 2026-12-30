use super::*;

#[test]
fn jars_are_saved_replaced_and_removed() {
    let temp = tempfile::tempdir().unwrap();
    let cookies = FileCookies::new(&temp.path().join("data"));
    assert_eq!(cookies.load("a-1"), Ok(None));
    assert_eq!(cookies.remove("a-1"), Ok(()));
    cookies.save("a-1", b"one").unwrap();
    cookies.save("b", b"other").unwrap();
    cookies.save("a-1", b"two").unwrap();
    assert_eq!(cookies.load("a-1"), Ok(Some(b"two".to_vec())));
    assert!(temp.path().join("data/cookies/a-1.age").is_file());
    cookies.remove("a-1").unwrap();
    assert_eq!(cookies.load("a-1"), Ok(None));
    assert_eq!(cookies.load("b"), Ok(Some(b"other".to_vec())));
}

#[test]
fn a_jar_set_aside_stays_on_disk() {
    let temp = tempfile::tempdir().unwrap();
    let cookies = FileCookies::new(temp.path());
    assert!(cookies.set_aside("a").is_err());
    cookies.save("a", b"damaged").unwrap();
    cookies.set_aside("a").unwrap();
    assert_eq!(cookies.load("a"), Ok(None));
    let files: Vec<_> = std::fs::read_dir(temp.path().join(COOKIES_DIR))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1);
    assert_eq!(std::fs::read(&files[0]).unwrap(), b"damaged");
}

#[test]
fn names_that_are_paths_are_refused_and_io_errors_reported() {
    let temp = tempfile::tempdir().unwrap();
    let cookies = FileCookies::new(temp.path());
    for name in ["", "../x", "a/b", "a.b"] {
        assert!(cookies.save(name, b"").is_err(), "{name}");
    }
    // A folder where the file should be.
    std::fs::create_dir_all(temp.path().join("cookies/a.age")).unwrap();
    assert!(cookies.load("a").is_err());
    assert!(cookies.remove("a").is_err());
    // A file where the folder should be.
    let blocked = temp.path().join("blocked");
    std::fs::create_dir(&blocked).unwrap();
    std::fs::write(blocked.join(COOKIES_DIR), "").unwrap();
    assert!(FileCookies::new(&blocked).save("a", b"").is_err());
}
