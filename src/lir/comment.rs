use super::{
    DocumentBlock, ImageHandle, Text,
    document::{block_image_handles, blocks_require_field_update},
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct WordCommentId(u32);

impl WordCommentId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordComment {
    id: WordCommentId,
    author: Text,
    initials: Option<Text>,
    blocks: Vec<DocumentBlock>,
}

impl WordComment {
    pub(crate) const fn new(
        id: WordCommentId,
        author: Text,
        initials: Option<Text>,
        blocks: Vec<DocumentBlock>,
    ) -> Self {
        Self {
            id,
            author,
            initials,
            blocks,
        }
    }

    pub(crate) const fn id(&self) -> WordCommentId {
        self.id
    }

    pub(crate) const fn author(&self) -> &Text {
        &self.author
    }

    pub(crate) fn initials(&self) -> Option<&Text> {
        self.initials.as_ref()
    }

    pub(crate) fn blocks(&self) -> &[DocumentBlock] {
        &self.blocks
    }

    pub(crate) fn image_handles(&self) -> impl Iterator<Item = ImageHandle> + '_ {
        block_image_handles(&self.blocks)
    }

    pub(crate) fn requires_field_update(&self) -> bool {
        blocks_require_field_update(&self.blocks)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordComments {
    comments: Vec<WordComment>,
}

impl WordComments {
    pub(crate) const fn new(comments: Vec<WordComment>) -> Self {
        Self { comments }
    }

    pub(crate) fn comments(&self) -> &[WordComment] {
        &self.comments
    }

    pub(crate) fn image_handles(&self) -> impl Iterator<Item = ImageHandle> + '_ {
        self.comments.iter().flat_map(WordComment::image_handles)
    }

    pub(crate) fn external_hyperlinks(&self) -> Vec<Text> {
        let mut urls = Vec::new();
        for comment in &self.comments {
            DocumentBlock::collect_external_hyperlinks(comment.blocks(), &mut urls);
        }
        urls
    }

    pub(crate) fn requires_field_update(&self) -> bool {
        self.comments.iter().any(WordComment::requires_field_update)
    }
}
