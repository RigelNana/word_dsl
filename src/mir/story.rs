use crate::source::SourceSpan;

use super::Block;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StoryId(u32);

impl StoryId {
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HeaderFooterSlot {
    Default,
    First,
    Even,
}

impl HeaderFooterSlot {
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Default => 0,
            Self::First => 1,
            Self::Even => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StoryKind {
    Main,
    Header(HeaderFooterSlot),
    Footer(HeaderFooterSlot),
    Footnotes,
    Endnotes,
    Comments,
    TextBox,
}

pub(crate) struct Story {
    kind: StoryKind,
    blocks: Vec<Block>,
    origin: SourceSpan,
}

impl Story {
    pub(crate) const fn new(kind: StoryKind, blocks: Vec<Block>, origin: SourceSpan) -> Self {
        Self {
            kind,
            blocks,
            origin,
        }
    }

    pub(crate) const fn kind(&self) -> StoryKind {
        self.kind
    }

    pub(crate) fn into_parts(self) -> (StoryKind, Vec<Block>, SourceSpan) {
        (self.kind, self.blocks, self.origin)
    }
}

pub(crate) struct StoryArena {
    stories: Vec<Story>,
    main: StoryId,
}

impl StoryArena {
    pub(crate) fn new(origin: SourceSpan) -> Self {
        Self {
            stories: vec![Story::new(StoryKind::Main, Vec::new(), origin)],
            main: StoryId::from_index(0),
        }
    }

    pub(crate) const fn main(&self) -> StoryId {
        self.main
    }

    pub(crate) fn append_main(&mut self, mut blocks: Vec<Block>) -> usize {
        let count = blocks.len();
        self.stories[self.main.index()].blocks.append(&mut blocks);
        count
    }

    pub(crate) fn register(&mut self, story: Story) -> StoryId {
        let id = StoryId::from_index(self.stories.len() as u32);
        self.stories.push(story);
        id
    }

    pub(crate) fn into_stories(self) -> (StoryId, Vec<Story>) {
        (self.main, self.stories)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StoryBinding {
    Inherit,
    Owned(StoryId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HeaderFooterReferences {
    headers: [StoryBinding; 3],
    footers: [StoryBinding; 3],
}

impl HeaderFooterReferences {
    pub(crate) const fn inherited() -> Self {
        Self {
            headers: [StoryBinding::Inherit; 3],
            footers: [StoryBinding::Inherit; 3],
        }
    }

    pub(crate) fn bind_header(&mut self, slot: HeaderFooterSlot, story: StoryId) {
        self.headers[slot.index()] = StoryBinding::Owned(story);
    }

    pub(crate) fn bind_footer(&mut self, slot: HeaderFooterSlot, story: StoryId) {
        self.footers[slot.index()] = StoryBinding::Owned(story);
    }

    pub(crate) const fn into_parts(self) -> ([StoryBinding; 3], [StoryBinding; 3]) {
        (self.headers, self.footers)
    }

    pub(crate) fn has_even(self) -> bool {
        matches!(self.headers[2], StoryBinding::Owned(_))
            || matches!(self.footers[2], StoryBinding::Owned(_))
    }
}
