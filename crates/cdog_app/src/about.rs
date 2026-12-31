//! What the app tells about itself: its version, its pages on the web and
//! whether there is a newer version.

use serde::{Deserialize, Serialize};
use url::Url;

/// This version of the app.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The project's page.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// The documentation as a website (GitHub Pages, built from `docs`).
const WEBSITE: &str = "https://daedaleus.github.io/api_client";

/// The page of the newest release, relative to the repository. It redirects
/// to `…/releases/tag/vX.Y.Z`, which is all the version check looks at.
const LATEST_RELEASE: &str = "releases/latest";

/// What comes before the version in the address of a release.
const RELEASE_TAG: &str = "/releases/tag/v";

/// A page the app can open in the browser. The UI names the page, never an
/// address, so it cannot be made to open anything else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum WebPage {
    /// The source code.
    Repository,
    /// The manual.
    Manual,
    /// The manual's introduction to secrets.
    Secrets,
    /// The manual's page about variables.
    Variables,
    /// The newest release with its downloads.
    LatestRelease,
    /// Reporting a bug or an idea.
    Issues,
    /// The licence.
    License,
}

/// A language the manual is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum ManualLanguage {
    /// German.
    De,
    /// English.
    En,
}

impl ManualLanguage {
    /// The folder of its pages.
    const fn folder(self) -> &'static str {
        match self {
            Self::De => "/de/manual/",
            Self::En => "/manual/",
        }
    }
}

impl WebPage {
    /// Its address; pages of the manual in `language`.
    #[must_use]
    pub fn url(self, language: ManualLanguage) -> Url {
        let path = match self {
            Self::Repository => "",
            Self::Manual => return address(WEBSITE, language.folder()),
            Self::Secrets => {
                return address(WEBSITE, &format!("{}secrets.html", language.folder()));
            }
            Self::Variables => {
                return address(WEBSITE, &format!("{}environments.html", language.folder()));
            }
            Self::LatestRelease => return latest_release(),
            Self::Issues => "/issues/new/choose",
            Self::License => "#license",
        };
        page(path)
    }
}

/// Where the newest version is looked up.
#[must_use]
pub fn latest_release() -> Url {
    page(&format!("/{LATEST_RELEASE}"))
}

/// `address` if it is one, else [`latest_release`]: tests must not ask the
/// project's page.
#[must_use]
pub fn latest_release_or(address: Option<&str>) -> Url {
    address
        .and_then(|address| address.parse().ok())
        .unwrap_or_else(latest_release)
}

/// A page below the repository.
fn page(path: &str) -> Url {
    address(REPOSITORY, path)
}

fn address(base: &str, path: &str) -> Url {
    Url::parse(&format!("{base}{path}")).expect("built from constants, checked by a test")
}

/// The version in the address of a release, if it is newer than `current`.
/// Anything that is no plain `X.Y.Z` (e.g. a pre-release) is no update.
pub(crate) fn newer_version(release: &str, current: &str) -> Option<String> {
    let (_, version) = release.rsplit_once(RELEASE_TAG)?;
    (numbers(version)? > numbers(current)?).then(|| version.to_owned())
}

fn numbers(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split('.').map(|part| part.parse().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(numbers)
}

#[cfg(test)]
#[path = "tests/about.rs"]
mod tests;
