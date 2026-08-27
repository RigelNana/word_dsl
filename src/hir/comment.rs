use crate::source::SourceSpan;

use super::{HirFlowId, InlineSequence, TextFragment};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct HirCommentId(u32);

impl HirCommentId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

pub(crate) struct CommentAuthor {
    name: TextFragment,
    initials: Option<TextFragment>,
}

impl CommentAuthor {
    pub(crate) const fn new(name: TextFragment, initials: Option<TextFragment>) -> Self {
        Self { name, initials }
    }

    pub(crate) fn into_parts(self) -> (TextFragment, Option<TextFragment>) {
        (self.name, self.initials)
    }
}

pub(crate) struct Comment {
    author: CommentAuthor,
    content: HirFlowId,
    origin: SourceSpan,
}

impl Comment {
    pub(crate) const fn new(author: CommentAuthor, content: HirFlowId, origin: SourceSpan) -> Self {
        Self {
            author,
            content,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (CommentAuthor, HirFlowId, SourceSpan) {
        (self.author, self.content, self.origin)
    }
}

pub(crate) struct CommentRange {
    comment: HirCommentId,
    content: InlineSequence,
    origin: SourceSpan,
}

impl CommentRange {
    pub(crate) const fn new(
        comment: HirCommentId,
        content: InlineSequence,
        origin: SourceSpan,
    ) -> Self {
        Self {
            comment,
            content,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (HirCommentId, InlineSequence, SourceSpan) {
        (self.comment, self.content, self.origin)
    }
}

pub(crate) struct CommentCatalog {
    comments: Vec<Comment>,
}

impl CommentCatalog {
    pub(crate) const fn new() -> Self {
        Self {
            comments: Vec::new(),
        }
    }

    pub(crate) fn register(&mut self, comment: Comment) -> HirCommentId {
        let id = HirCommentId::from_index(self.comments.len());
        self.comments.push(comment);
        id
    }

    pub(crate) fn into_comments(self) -> Vec<Comment> {
        self.comments
    }
}
