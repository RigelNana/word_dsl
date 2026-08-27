use crate::source::SourceSpan;

use super::PropertyText;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MirRevisionId(u32);

impl MirRevisionId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RevisionKind {
    Insert,
    Delete,
}

pub(crate) struct Revision {
    kind: RevisionKind,
    author: PropertyText,
    date: Option<PropertyText>,
    origin: SourceSpan,
}

impl Revision {
    pub(crate) const fn new(
        kind: RevisionKind,
        author: PropertyText,
        date: Option<PropertyText>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            kind,
            author,
            date,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (RevisionKind, PropertyText, Option<PropertyText>, SourceSpan) {
        (self.kind, self.author, self.date, self.origin)
    }
}

pub(crate) struct RevisionCatalog {
    revisions: Vec<Revision>,
}

impl RevisionCatalog {
    pub(crate) const fn new(revisions: Vec<Revision>) -> Self {
        Self { revisions }
    }

    pub(crate) fn into_revisions(self) -> Vec<Revision> {
        self.revisions
    }
}
