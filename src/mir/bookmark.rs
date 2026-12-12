use crate::source::SourceSpan;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct MirBookmarkId(u32);

impl MirBookmarkId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

pub(crate) struct BookmarkSymbol {
    origin: SourceSpan,
}

impl BookmarkSymbol {
    pub(crate) const fn new(origin: SourceSpan) -> Self {
        Self { origin }
    }

    pub(crate) const fn origin(&self) -> SourceSpan {
        self.origin
    }
}

pub(crate) struct BookmarkCatalog {
    bookmarks: Vec<BookmarkSymbol>,
}

impl BookmarkCatalog {
    pub(crate) const fn new(bookmarks: Vec<BookmarkSymbol>) -> Self {
        Self { bookmarks }
    }

    pub(crate) fn into_bookmarks(self) -> Vec<BookmarkSymbol> {
        self.bookmarks
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum HyperlinkTarget {
    External(super::PropertyText),
    Internal(MirBookmarkId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordHyperlink {
    target: HyperlinkTarget,
    tooltip: Option<super::PropertyText>,
}

impl WordHyperlink {
    pub(crate) const fn new(target: HyperlinkTarget, tooltip: Option<super::PropertyText>) -> Self {
        Self { target, tooltip }
    }

    pub(crate) fn into_parts(self) -> (HyperlinkTarget, Option<super::PropertyText>) {
        (self.target, self.tooltip)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum RangeEventKind {
    BookmarkStart(MirBookmarkId),
    BookmarkEnd(MirBookmarkId),
    CommentStart(super::MirCommentId),
    CommentEnd(super::MirCommentId),
    RevisionStart(super::MirRevisionId),
    RevisionEnd(super::MirRevisionId),
    ContentControlStart(Box<super::WordContentControlProperties>),
    ContentControlEnd(super::WordContentControlId),
    HyperlinkStart(Box<WordHyperlink>),
    HyperlinkEnd,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RangeEvent {
    run_boundary: usize,
    kind: RangeEventKind,
    origin: SourceSpan,
}

impl RangeEvent {
    pub(crate) const fn new(run_boundary: usize, kind: RangeEventKind, origin: SourceSpan) -> Self {
        Self {
            run_boundary,
            kind,
            origin,
        }
    }

    pub(crate) const fn bookmark_start(
        run_boundary: usize,
        bookmark: MirBookmarkId,
        origin: SourceSpan,
    ) -> Self {
        Self {
            run_boundary,
            kind: RangeEventKind::BookmarkStart(bookmark),
            origin,
        }
    }

    pub(crate) const fn bookmark_end(
        run_boundary: usize,
        bookmark: MirBookmarkId,
        origin: SourceSpan,
    ) -> Self {
        Self {
            run_boundary,
            kind: RangeEventKind::BookmarkEnd(bookmark),
            origin,
        }
    }
    pub(crate) const fn comment_start(
        run_boundary: usize,
        comment: super::MirCommentId,
        origin: SourceSpan,
    ) -> Self {
        Self {
            run_boundary,
            kind: RangeEventKind::CommentStart(comment),
            origin,
        }
    }

    pub(crate) const fn comment_end(
        run_boundary: usize,
        comment: super::MirCommentId,
        origin: SourceSpan,
    ) -> Self {
        Self {
            run_boundary,
            kind: RangeEventKind::CommentEnd(comment),
            origin,
        }
    }
    pub(crate) const fn revision_start(
        run_boundary: usize,
        revision: super::MirRevisionId,
        origin: SourceSpan,
    ) -> Self {
        Self {
            run_boundary,
            kind: RangeEventKind::RevisionStart(revision),
            origin,
        }
    }

    pub(crate) const fn revision_end(
        run_boundary: usize,
        revision: super::MirRevisionId,
        origin: SourceSpan,
    ) -> Self {
        Self {
            run_boundary,
            kind: RangeEventKind::RevisionEnd(revision),
            origin,
        }
    }
    pub(crate) fn content_control_start(
        run_boundary: usize,
        properties: super::WordContentControlProperties,
        origin: SourceSpan,
    ) -> Self {
        Self {
            run_boundary,
            kind: RangeEventKind::ContentControlStart(Box::new(properties)),
            origin,
        }
    }

    pub(crate) const fn content_control_end(
        run_boundary: usize,
        id: super::WordContentControlId,
        origin: SourceSpan,
    ) -> Self {
        Self {
            run_boundary,
            kind: RangeEventKind::ContentControlEnd(id),
            origin,
        }
    }

    pub(crate) fn hyperlink_start(
        run_boundary: usize,
        hyperlink: WordHyperlink,
        origin: SourceSpan,
    ) -> Self {
        Self {
            run_boundary,
            kind: RangeEventKind::HyperlinkStart(Box::new(hyperlink)),
            origin,
        }
    }

    pub(crate) const fn hyperlink_end(run_boundary: usize, origin: SourceSpan) -> Self {
        Self {
            run_boundary,
            kind: RangeEventKind::HyperlinkEnd,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (usize, RangeEventKind, SourceSpan) {
        (self.run_boundary, self.kind, self.origin)
    }
}
