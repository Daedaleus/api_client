use super::*;

const RELEASES: &str = "https://github.com/Daedaleus/api_client/releases/tag/v";

#[test]
fn only_a_higher_version_is_an_update() {
    let newer = |version: &str| newer_version(&format!("{RELEASES}{version}"), "0.4.9");
    assert_eq!(newer("0.4.10").as_deref(), Some("0.4.10"));
    assert_eq!(newer("0.5.0").as_deref(), Some("0.5.0"));
    assert_eq!(newer("1.0.0").as_deref(), Some("1.0.0"));
    for version in [
        "0.4.9",
        "0.4.8",
        "0.3.12",
        "0.5.0-rc.1",
        "0.5",
        "0.5.0.1",
        "",
    ] {
        assert_eq!(newer(version), None, "{version}");
    }
    // No release yet: GitHub leads to the list.
    assert_eq!(
        newer_version("https://github.com/Daedaleus/api_client/releases", "0.4.9"),
        None
    );
}

#[test]
fn another_address_can_be_asked() {
    let local = "http://127.0.0.1:8080/releases/latest";
    assert_eq!(latest_release_or(Some(local)).as_str(), local);
    assert_eq!(latest_release_or(Some("nope")), latest_release());
    assert_eq!(latest_release_or(None), latest_release());
}

#[test]
fn every_page_belongs_to_the_project() {
    for page in [
        WebPage::Repository,
        WebPage::Manual,
        WebPage::Secrets,
        WebPage::Variables,
        WebPage::LatestRelease,
        WebPage::Issues,
        WebPage::License,
    ] {
        let url = page.url(ManualLanguage::En);
        let ours = [REPOSITORY, WEBSITE]
            .iter()
            .any(|base| url.as_str().starts_with(base));
        assert!(ours, "{url}");
        assert_eq!(url.scheme(), "https");
    }
}

#[test]
fn the_manual_opens_in_the_language_of_the_app_and_exists() {
    let docs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for page in [WebPage::Manual, WebPage::Secrets] {
        let [german, english] = [ManualLanguage::De, ManualLanguage::En].map(|language| {
            let url = page.url(language);
            let path = url.as_str().strip_prefix(WEBSITE).unwrap().to_owned();
            // The website is built from these files.
            let file = if path.ends_with('/') {
                format!("docs{path}README.md")
            } else {
                format!("docs{}", path.replace(".html", ".md"))
            };
            assert!(docs.join(&file).is_file(), "{file}");
            path
        });
        assert_ne!(german, english);
        assert!(german.contains("/de/"), "{german}");
    }
}
