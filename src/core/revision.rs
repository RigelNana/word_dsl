use crate::source::SourceSpan;

use super::{InlineSequence, TextFragment};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CoreRevisionId(u32);

impl CoreRevisionId {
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
    author: TextFragment,
    date: Option<TextFragment>,
    origin: SourceSpan,
}

impl Revision {
    pub(crate) const fn new(
        kind: RevisionKind,
        author: TextFragment,
        date: Option<TextFragment>,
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
    ) -> (RevisionKind, TextFragment, Option<TextFragment>, SourceSpan) {
        (self.kind, self.author, self.date, self.origin)
    }
}

pub(crate) struct RevisionCatalog {
    revisions: Vec<Revision>,
}

impl RevisionCatalog {
    pub(crate) const fn new() -> Self {
        Self {
            revisions: Vec::new(),
        }
    }

    pub(crate) fn register(&mut self, revision: Revision) -> CoreRevisionId {
        let id = CoreRevisionId::from_index(self.revisions.len());
        self.revisions.push(revision);
        id
    }

    pub(crate) fn into_revisions(self) -> Vec<Revision> {
        self.revisions
    }
}

pub(crate) struct RevisionRange {
    revision: CoreRevisionId,
    content: InlineSequence,
    origin: SourceSpan,
}

impl RevisionRange {
    pub(crate) const fn new(
        revision: CoreRevisionId,
        content: InlineSequence,
        origin: SourceSpan,
    ) -> Self {
        Self {
            revision,
            content,
            origin,
        }
    }

    pub(crate) fn content_mut(&mut self) -> &mut InlineSequence {
        &mut self.content
    }

    pub(crate) fn into_parts(self) -> (CoreRevisionId, InlineSequence, SourceSpan) {
        (self.revision, self.content, self.origin)
    }
}
