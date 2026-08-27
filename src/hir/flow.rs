use crate::source::SourceSpan;

use super::Block;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HirFlowId(u32);

impl HirFlowId {
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

pub(crate) struct Flow {
    blocks: Vec<Block>,
    origin: SourceSpan,
}

impl Flow {
    pub(crate) const fn new(blocks: Vec<Block>, origin: SourceSpan) -> Self {
        Self { blocks, origin }
    }

    pub(crate) fn into_parts(self) -> (Vec<Block>, SourceSpan) {
        (self.blocks, self.origin)
    }
}

pub(crate) struct FlowArena {
    flows: Vec<Flow>,
}

impl FlowArena {
    pub(crate) const fn new() -> Self {
        Self { flows: Vec::new() }
    }

    pub(crate) fn register(&mut self, flow: Flow) -> HirFlowId {
        let id = HirFlowId::from_index(self.flows.len() as u32);
        self.flows.push(flow);
        id
    }

    pub(crate) fn into_flows(self) -> Vec<Flow> {
        self.flows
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
pub(crate) enum HeaderFooterKind {
    Header,
    Footer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HirRegionId(u32);

impl HirRegionId {
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

pub(crate) struct Region {
    kind: HeaderFooterKind,
    slot: HeaderFooterSlot,
    flow: HirFlowId,
    origin: SourceSpan,
}

impl Region {
    pub(crate) const fn new(
        kind: HeaderFooterKind,
        slot: HeaderFooterSlot,
        flow: HirFlowId,
        origin: SourceSpan,
    ) -> Self {
        Self {
            kind,
            slot,
            flow,
            origin,
        }
    }

    pub(crate) const fn into_parts(
        self,
    ) -> (HeaderFooterKind, HeaderFooterSlot, HirFlowId, SourceSpan) {
        (self.kind, self.slot, self.flow, self.origin)
    }
}

pub(crate) struct RegionCatalog {
    regions: Vec<Region>,
}

impl RegionCatalog {
    pub(crate) const fn new() -> Self {
        Self {
            regions: Vec::new(),
        }
    }

    pub(crate) fn register(&mut self, region: Region) -> HirRegionId {
        let id = HirRegionId::from_index(self.regions.len() as u32);
        self.regions.push(region);
        id
    }

    pub(crate) fn into_regions(self) -> Vec<Region> {
        self.regions
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RegionBinding {
    Inherit,
    Owned(HirRegionId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HeaderFooterBinding {
    headers: [RegionBinding; 3],
    footers: [RegionBinding; 3],
}

impl HeaderFooterBinding {
    pub(crate) const fn inherited() -> Self {
        Self {
            headers: [RegionBinding::Inherit; 3],
            footers: [RegionBinding::Inherit; 3],
        }
    }

    pub(crate) fn bind(
        &mut self,
        kind: HeaderFooterKind,
        slot: HeaderFooterSlot,
        region: HirRegionId,
    ) {
        match kind {
            HeaderFooterKind::Header => self.headers[slot.index()] = RegionBinding::Owned(region),
            HeaderFooterKind::Footer => self.footers[slot.index()] = RegionBinding::Owned(region),
        }
    }

    pub(crate) const fn into_parts(self) -> ([RegionBinding; 3], [RegionBinding; 3]) {
        (self.headers, self.footers)
    }
}
