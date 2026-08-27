use super::{
    WordBookmark, WordBookmarkId, WordCommentId, WordContentControlProperties, WordRevision,
    WordRevisionKind,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum RangeMarkerKind {
    BookmarkStart(WordBookmark),
    BookmarkEnd(WordBookmarkId),
    CommentStart(WordCommentId),
    CommentEnd(WordCommentId),
    RevisionStart(WordRevision),
    RevisionEnd(WordRevisionKind),
    ContentControlStart(WordContentControlProperties),
    ContentControlEnd,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RangeMarker {
    run_boundary: usize,
    kind: RangeMarkerKind,
}

impl RangeMarker {
    pub(crate) const fn bookmark_start(run_boundary: usize, bookmark: WordBookmark) -> Self {
        Self {
            run_boundary,
            kind: RangeMarkerKind::BookmarkStart(bookmark),
        }
    }

    pub(crate) const fn bookmark_end(run_boundary: usize, bookmark: WordBookmarkId) -> Self {
        Self {
            run_boundary,
            kind: RangeMarkerKind::BookmarkEnd(bookmark),
        }
    }

    pub(crate) const fn comment_start(run_boundary: usize, comment: WordCommentId) -> Self {
        Self {
            run_boundary,
            kind: RangeMarkerKind::CommentStart(comment),
        }
    }

    pub(crate) const fn comment_end(run_boundary: usize, comment: WordCommentId) -> Self {
        Self {
            run_boundary,
            kind: RangeMarkerKind::CommentEnd(comment),
        }
    }
    pub(crate) const fn revision_start(run_boundary: usize, revision: WordRevision) -> Self {
        Self {
            run_boundary,
            kind: RangeMarkerKind::RevisionStart(revision),
        }
    }

    pub(crate) const fn revision_end(run_boundary: usize, kind: WordRevisionKind) -> Self {
        Self {
            run_boundary,
            kind: RangeMarkerKind::RevisionEnd(kind),
        }
    }

    pub(crate) const fn content_control_start(
        run_boundary: usize,
        properties: WordContentControlProperties,
    ) -> Self {
        Self {
            run_boundary,
            kind: RangeMarkerKind::ContentControlStart(properties),
        }
    }

    pub(crate) const fn content_control_end(run_boundary: usize) -> Self {
        Self {
            run_boundary,
            kind: RangeMarkerKind::ContentControlEnd,
        }
    }

    pub(crate) const fn parts(&self) -> (usize, &RangeMarkerKind) {
        (self.run_boundary, &self.kind)
    }
}
