use indexmap::IndexMap;

use crate::diagnostic::Diagnostic;
use crate::hir;

use super::{FlowLowerContext, HirLower};
use crate::mir::{
    HeaderFooterSlot, ImageResourceId, NumberingCatalog, PixelDimensions, Story, StoryArena,
    StoryKind,
};

impl HirLower {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_region_story(
        binding: hir::RegionBinding,
        expected_kind: hir::HeaderFooterKind,
        expected_slot: hir::HeaderFooterSlot,
        regions: &mut [Option<hir::Region>],
        flows: &mut [Option<hir::Flow>],
        resource_by_asset: &[Option<(ImageResourceId, PixelDimensions)>],
        includes_headings: &mut bool,
        has_math: &mut bool,
        content_width_twips: u32,
        hir_numberings: &hir::NumberingCatalog,
        numbering: &mut NumberingCatalog,
        stories: &mut StoryArena,
        next_fit_text_id: &mut u32,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Story> {
        let hir::RegionBinding::Owned(region) = binding else {
            return None;
        };
        let (kind, slot, flow, origin) = regions[region.index()]
            .take()
            .expect("each HIR region must have exactly one owner")
            .into_parts();
        debug_assert_eq!(kind, expected_kind);
        debug_assert_eq!(slot, expected_slot);
        let (blocks, _) = flows[flow.index()]
            .take()
            .expect("each HIR region flow must have exactly one owner")
            .into_parts();
        let mut region_lists = IndexMap::new();
        let mut context = FlowLowerContext {
            resource_by_asset,
            includes_headings,
            has_math,
            content_width_twips,
            hir_numberings,
            numbering,
            story_lists: &mut region_lists,
            flows,
            stories,
            next_fit_text_id,
            diagnostics,
        };
        let blocks = Self::lower_flow(blocks, &mut context, None);
        let slot = Self::mir_header_footer_slot(slot);
        let kind = match kind {
            hir::HeaderFooterKind::Header => StoryKind::Header(slot),
            hir::HeaderFooterKind::Footer => StoryKind::Footer(slot),
        };
        Some(Story::new(kind, blocks, origin))
    }

    pub(super) fn header_footer_slot(index: usize) -> hir::HeaderFooterSlot {
        match index {
            0 => hir::HeaderFooterSlot::Default,
            1 => hir::HeaderFooterSlot::First,
            2 => hir::HeaderFooterSlot::Even,
            _ => unreachable!("header/footer binding contains exactly three slots"),
        }
    }

    pub(super) const fn mir_header_footer_slot(slot: hir::HeaderFooterSlot) -> HeaderFooterSlot {
        match slot {
            hir::HeaderFooterSlot::Default => HeaderFooterSlot::Default,
            hir::HeaderFooterSlot::First => HeaderFooterSlot::First,
            hir::HeaderFooterSlot::Even => HeaderFooterSlot::Even,
        }
    }
}
