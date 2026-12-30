//! What an update from the source will do, for the user to look at and
//! decide on before anything is written.

use cdog_domain::source::SourceField;
use cdog_interchange::update::{Note, NoteKind};
use serde::{Deserialize, Serialize};

/// A part of a request that updates compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum SourceFieldView {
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

impl From<SourceField> for SourceFieldView {
    fn from(field: SourceField) -> Self {
        match field {
            SourceField::Name => Self::Name,
            SourceField::Url => Self::Url,
            SourceField::Headers => Self::Headers,
            SourceField::Body => Self::Body,
            SourceField::Docs => Self::Docs,
        }
    }
}

impl From<SourceFieldView> for SourceField {
    fn from(field: SourceFieldView) -> Self {
        match field {
            SourceFieldView::Name => Self::Name,
            SourceFieldView::Url => Self::Url,
            SourceFieldView::Headers => Self::Headers,
            SourceFieldView::Body => Self::Body,
            SourceFieldView::Docs => Self::Docs,
        }
    }
}

/// What an update means for a request or variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum UpdateKindView {
    /// The request is new.
    Added,
    /// The collection variable is new.
    VariableAdded,
    /// The field follows the source.
    Changed,
    /// The user's version differs from the source: it stays unless the user
    /// decides otherwise.
    Conflict,
    /// The request is no longer in the source; it stays.
    Gone,
}

/// One entry of an update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UpdateNoteView {
    /// What happens.
    pub kind: UpdateKindView,
    /// Name of the request or variable.
    pub item: String,
    /// The request's method (not for variables).
    pub method: Option<String>,
    /// The request in the collection, if it is in there already.
    pub request_id: Option<String>,
    /// The field, for `changed` and `conflict`.
    pub field: Option<SourceFieldView>,
    /// The field as it is in the collection, as text.
    pub mine: Option<String>,
    /// The field as it is in the source, as text.
    pub theirs: Option<String>,
}

impl From<Note> for UpdateNoteView {
    fn from(note: Note) -> Self {
        let (kind, field) = match note.kind {
            NoteKind::Added => (UpdateKindView::Added, None),
            NoteKind::VariableAdded => (UpdateKindView::VariableAdded, None),
            NoteKind::Updated(field) => (UpdateKindView::Changed, Some(field)),
            NoteKind::Kept(field) => (UpdateKindView::Conflict, Some(field)),
            NoteKind::Gone => (UpdateKindView::Gone, None),
        };
        let (mine, theirs) = note
            .versions
            .map(|versions| (versions.mine, versions.theirs))
            .unzip();
        Self {
            kind,
            item: note.item,
            method: note.method,
            request_id: note.request.map(|id| id.to_string()),
            field: field.map(Into::into),
            mine,
            theirs,
        }
    }
}

/// A field the user wants from the source although theirs differs.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TakenFieldView {
    /// The request.
    pub request_id: String,
    /// The field.
    pub field: SourceFieldView,
}
