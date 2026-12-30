//! What each role may do: the status every request is expected to answer
//! with per environment. Recorded once, it shows later when a role can
//! suddenly do more (or less) than it should.

use crate::collection::ItemId;

/// The expectations of a collection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExpectedAccess {
    /// The request or folder sent first for every role, e.g. a login.
    pub before: Option<ItemId>,
    /// Per request, in the order they were recorded.
    pub requests: Vec<ExpectedRequest>,
}

/// What is expected of one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedRequest {
    /// The request.
    pub id: ItemId,
    /// Its path of names when recorded, for people reading the file.
    pub name: String,
    /// Per environment.
    pub statuses: Vec<ExpectedStatus>,
}

/// The status expected with one environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedStatus {
    /// The environment.
    pub environment: ItemId,
    /// Its path of names when recorded, for people reading the file.
    pub name: String,
    /// The status code.
    pub status: u16,
}

impl ExpectedAccess {
    /// Whether nothing is expected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.requests.is_empty()
    }

    /// The status expected of `request` with `environment`, if recorded.
    #[must_use]
    pub fn status(&self, request: ItemId, environment: ItemId) -> Option<u16> {
        self.requests
            .iter()
            .find(|expected| expected.id == request)?
            .statuses
            .iter()
            .find(|expected| expected.environment == environment)
            .map(|expected| expected.status)
    }

    /// Records a status in place of an earlier one.
    pub fn expect(&mut self, request: ItemId, request_name: &str, status: ExpectedStatus) {
        let Some(known) = self.requests.iter_mut().find(|known| known.id == request) else {
            self.requests.push(ExpectedRequest {
                id: request,
                name: request_name.to_owned(),
                statuses: vec![status],
            });
            return;
        };
        request_name.clone_into(&mut known.name);
        // In its place, so git shows only what changed.
        let same_role = |earlier: &&mut ExpectedStatus| earlier.environment == status.environment;
        match known.statuses.iter_mut().find(same_role) {
            Some(earlier) => *earlier = status,
            None => known.statuses.push(status),
        }
    }

    /// Expects nothing any more of `request` with `environment`. The request
    /// keeps its place until [`Self::tidy`].
    pub fn forget(&mut self, request: ItemId, environment: ItemId) {
        for known in self.requests.iter_mut().filter(|known| known.id == request) {
            known
                .statuses
                .retain(|status| status.environment != environment);
        }
    }

    /// Drops requests nothing is expected of.
    pub fn tidy(&mut self) {
        self.requests.retain(|request| !request.statuses.is_empty());
    }
}

#[cfg(test)]
#[path = "tests/access.rs"]
mod tests;
