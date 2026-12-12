use crate::source::SourceSpan;

use super::{Block, InlineSequence, TextFragment};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct CoreCommentId(u32);

impl CoreCommentId {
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
    blocks: Vec<Block>,
    origin: SourceSpan,
}

impl Comment {
    pub(crate) const fn new(author: CommentAuthor, blocks: Vec<Block>, origin: SourceSpan) -> Self {
        Self {
            author,
            blocks,
            origin,
        }
    }

    pub(crate) fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }

    pub(crate) fn into_parts(self) -> (CommentAuthor, Vec<Block>, SourceSpan) {
        (self.author, self.blocks, self.origin)
    }
}

pub(crate) struct CommentRange {
    comment: CoreCommentId,
    content: InlineSequence,
    origin: SourceSpan,
}

impl CommentRange {
    pub(crate) const fn new(
        comment: CoreCommentId,
        content: InlineSequence,
        origin: SourceSpan,
    ) -> Self {
        Self {
            comment,
            content,
            origin,
        }
    }

    pub(crate) fn content_mut(&mut self) -> &mut InlineSequence {
        &mut self.content
    }

    pub(crate) fn into_parts(self) -> (CoreCommentId, InlineSequence, SourceSpan) {
        (self.comment, self.content, self.origin)
    }
}

#[derive(Default)]
pub(crate) struct CommentCatalog {
    comments: Vec<Comment>,
}

impl CommentCatalog {
    pub(crate) fn register(&mut self, comment: Comment) -> CoreCommentId {
        let id = CoreCommentId::from_index(self.comments.len());
        self.comments.push(comment);
        id
    }

    pub(crate) fn comments_mut(&mut self) -> &mut [Comment] {
        &mut self.comments
    }

    pub(crate) fn into_comments(self) -> Vec<Comment> {
        self.comments
    }
}
