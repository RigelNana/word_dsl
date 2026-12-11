use super::{DocumentBlock, ImageHandle, document};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HeaderFooterSlot {
    Default,
    First,
    Even,
}

impl HeaderFooterSlot {
    pub(crate) const fn as_ooxml(self) -> &'static str {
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

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct HeaderFooterHandle(u32);

impl HeaderFooterHandle {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HeaderFooterPart {
    kind: HeaderFooterKind,
    blocks: Vec<DocumentBlock>,
}

impl HeaderFooterPart {
    pub(crate) const fn new(kind: HeaderFooterKind, blocks: Vec<DocumentBlock>) -> Self {
        Self { kind, blocks }
    }

    pub(crate) const fn kind(&self) -> HeaderFooterKind {
        self.kind
    }

    pub(crate) fn requires_field_update(&self) -> bool {
        document::blocks_require_field_update(&self.blocks)
    }

    pub(crate) fn image_handles(&self) -> impl Iterator<Item = ImageHandle> + '_ {
        document::block_image_handles(&self.blocks)
    }

    pub(crate) fn external_hyperlinks(&self) -> Vec<super::Text> {
        let mut urls = Vec::new();
        DocumentBlock::collect_external_hyperlinks(&self.blocks, &mut urls);
        urls
    }

    pub(crate) fn blocks(&self) -> &[DocumentBlock] {
        &self.blocks
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HeaderFooterReference {
    slot: HeaderFooterSlot,
    handle: HeaderFooterHandle,
}

impl HeaderFooterReference {
    pub(crate) const fn new(slot: HeaderFooterSlot, handle: HeaderFooterHandle) -> Self {
        Self { slot, handle }
    }

    pub(crate) const fn slot(self) -> HeaderFooterSlot {
        self.slot
    }

    pub(crate) const fn handle(self) -> HeaderFooterHandle {
        self.handle
    }
}
