use crate::source::SourceSpan;

use super::Block;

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

    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::First => "first",
            Self::Even => "even",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HeaderFooterKind {
    Header,
    Footer,
}

impl HeaderFooterKind {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Header => "header",
            Self::Footer => "footer",
        }
    }
}

pub(crate) struct HeaderFooterRegion {
    kind: HeaderFooterKind,
    slot: HeaderFooterSlot,
    blocks: Vec<Block>,
    origin: SourceSpan,
}

impl HeaderFooterRegion {
    pub(crate) const fn new(
        kind: HeaderFooterKind,
        slot: HeaderFooterSlot,
        blocks: Vec<Block>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            kind,
            slot,
            blocks,
            origin,
        }
    }

    pub(crate) fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }

    pub(crate) fn into_parts(self) -> (HeaderFooterKind, HeaderFooterSlot, Vec<Block>, SourceSpan) {
        (self.kind, self.slot, self.blocks, self.origin)
    }
}
