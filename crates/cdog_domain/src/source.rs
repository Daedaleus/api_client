//! Where an imported collection came from: enough to update it later
//! without losing what the user changed.
//!
//! For every request that came from the source its fields at that time are
//! kept as fingerprints. A field that still has its fingerprint was not
//! touched by the user, so a newer version of the source may replace it.

use crate::collection::ItemId;

/// The source of an imported collection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImportSource {
    /// The address it was downloaded from; `None` for a file.
    pub url: Option<String>,
    /// The requests that came from it.
    pub requests: Vec<SourceRequest>,
}

/// A request as it was in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRequest {
    /// What identifies it in the source, e.g. `GET {{baseUrl}}/pets`.
    pub key: String,
    /// The request in the collection.
    pub id: ItemId,
    /// Its fields.
    pub fingerprints: Fingerprints,
}

/// A part of a request that a newer version of the source may replace.
/// Auth, variables, scripts and settings always stay the user's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceField {
    /// The display name.
    Name,
    /// Method and URL.
    Url,
    /// The headers.
    Headers,
    /// The body.
    Body,
    /// The documentation.
    Docs,
}

impl SourceField {
    /// Every field, in the order they are reported.
    pub const ALL: [Self; 5] = [Self::Name, Self::Url, Self::Headers, Self::Body, Self::Docs];

    /// Its stable name in files.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Url => "url",
            Self::Headers => "headers",
            Self::Body => "body",
            Self::Docs => "docs",
        }
    }
}

/// One fingerprint per [`SourceField`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Fingerprints([String; SourceField::ALL.len()]);

impl Fingerprints {
    /// The fingerprints `of` gives for each field.
    #[must_use]
    pub fn new(of: impl FnMut(SourceField) -> String) -> Self {
        Self(SourceField::ALL.map(of))
    }

    /// The fingerprint of `field`.
    #[must_use]
    pub fn get(&self, field: SourceField) -> &str {
        &self.0[field as usize]
    }
}
