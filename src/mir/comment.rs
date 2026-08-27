use crate::source::SourceSpan;

use super::{PropertyText, StoryId};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct MirCommentId(u32);

impl MirCommentId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

pub(crate) struct CommentAuthor {
    name: PropertyText,
    initials: Option<PropertyText>,
}

impl CommentAuthor {
    pub(crate) const fn new(name: PropertyText, initials: Option<PropertyText>) -> Self {
        Self { name, initials }
    }

    pub(crate) fn into_parts(self) -> (PropertyText, Option<PropertyText>) {
        (self.name, self.initials)
    }
}

pub(crate) struct Comment {
    author: CommentAuthor,
    story: StoryId,
    origin: SourceSpan,
}

impl Comment {
    pub(crate) const fn new(author: CommentAuthor, story: StoryId, origin: SourceSpan) -> Self {
        Self {
            author,
            story,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (CommentAuthor, StoryId, SourceSpan) {
        (self.author, self.story, self.origin)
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

    pub(crate) fn register(&mut self, comment: Comment) -> MirCommentId {
        let id = MirCommentId::from_index(self.comments.len());
        self.comments.push(comment);
        id
    }

    pub(crate) fn into_comments(self) -> Vec<Comment> {
        self.comments
    }
}
