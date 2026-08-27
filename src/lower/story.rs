use crate::diagnostic::Diagnostic;
use crate::lir::{
    DocumentBlock, Emu, EmuSize, HeaderFooterHandle, HeaderFooterReference, HeaderFooterSlot,
    WordBodyMargins, WordHorizontalRelativeTo, WordTextbox, WordTextboxWrap,
    WordVerticalRelativeTo, WordWrapMargins,
};
use crate::mir;

use super::MirLower;

impl MirLower {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_story_blocks(
        blocks: Vec<mir::Block>,
        note_references: &[crate::lir::NoteReference],
        bookmarks: &[crate::lir::WordBookmark],
        comments: &[crate::lir::WordCommentId],
        revisions: &[crate::lir::WordRevision],
        stories: &mut [Option<mir::Story>],
        next_drawing_id: &mut u32,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<DocumentBlock> {
        let mut lowered = Vec::with_capacity(blocks.len());
        for block in blocks {
            match block {
                mir::Block::Paragraph(paragraph) => {
                    lowered.push(DocumentBlock::Paragraph(Self::lower_paragraph(
                        paragraph,
                        note_references,
                        bookmarks,
                        comments,
                        revisions,
                        diagnostics,
                    )));
                }
                mir::Block::Table(table) => {
                    lowered.push(DocumentBlock::Table(Self::lower_table(
                        table,
                        note_references,
                        bookmarks,
                        comments,
                        revisions,
                        stories,
                        next_drawing_id,
                        diagnostics,
                    )));
                }
                mir::Block::Drawing(drawing) => {
                    if let Some(image) =
                        Self::lower_inline_image(drawing, *next_drawing_id, diagnostics)
                    {
                        lowered.push(DocumentBlock::InlineImage(image));
                        *next_drawing_id = next_drawing_id
                            .checked_add(1)
                            .expect("a Vec cannot contain more than u32::MAX drawings");
                    }
                }
                mir::Block::Textbox(textbox) => {
                    if let Some(textbox) = Self::lower_textbox(
                        textbox,
                        note_references,
                        bookmarks,
                        comments,
                        revisions,
                        stories,
                        next_drawing_id,
                        diagnostics,
                    ) {
                        lowered.push(DocumentBlock::Textbox(textbox));
                    }
                }
                mir::Block::ContentControl(control) => {
                    let (properties, blocks, origin) = control.into_parts();
                    lowered.push(DocumentBlock::ContentControl(
                        crate::lir::WordContentControl::new(
                            Self::lower_content_control_properties(properties),
                            Self::lower_story_blocks(
                                blocks,
                                note_references,
                                bookmarks,
                                comments,
                                revisions,
                                stories,
                                next_drawing_id,
                                diagnostics,
                            ),
                            origin,
                        ),
                    ));
                }
            }
        }
        lowered
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_textbox(
        textbox: mir::Textbox,
        note_references: &[crate::lir::NoteReference],
        bookmarks: &[crate::lir::WordBookmark],
        comments: &[crate::lir::WordCommentId],
        revisions: &[crate::lir::WordRevision],
        stories: &mut [Option<mir::Story>],
        next_drawing_id: &mut u32,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<WordTextbox> {
        let document_property_id = *next_drawing_id;
        *next_drawing_id = next_drawing_id
            .checked_add(1)
            .expect("a Vec cannot contain more than u32::MAX drawings");
        let (
            extent,
            x,
            y,
            horizontal_relative_to,
            vertical_relative_to,
            wrap,
            margins,
            wrap_margins,
            z_index,
            allow_overlap,
            lock_anchor,
            lock_position,
            lock_size,
            visible,
            name,
            story_id,
            textbox_origin,
        ) = textbox.into_parts();
        let (story_kind, blocks, _) = stories[story_id.index()]
            .take()
            .expect("each MIR textbox story must have exactly one owner")
            .into_parts();
        debug_assert_eq!(story_kind, mir::StoryKind::TextBox);
        let blocks = Self::lower_story_blocks(
            blocks,
            note_references,
            bookmarks,
            comments,
            revisions,
            stories,
            next_drawing_id,
            diagnostics,
        );
        let (width, height) = extent.into_parts();
        let lower_emu = |value: mir::Emu| Emu::from_validated(value.value());
        let name = match name {
            Some(name) => name,
            None => format!("Text Box {document_property_id}"),
        };
        let (behind_doc, wrap) = match wrap {
            mir::WordTextboxWrap::BehindText => (true, WordTextboxWrap::None),
            mir::WordTextboxWrap::InFrontOfText => (false, WordTextboxWrap::None),
            mir::WordTextboxWrap::None => (false, WordTextboxWrap::None),
            mir::WordTextboxWrap::Square => (false, WordTextboxWrap::Square),
            mir::WordTextboxWrap::Tight => (false, WordTextboxWrap::Tight),
            mir::WordTextboxWrap::Through => (false, WordTextboxWrap::Through),
            mir::WordTextboxWrap::TopAndBottom => (false, WordTextboxWrap::TopAndBottom),
        };
        let (top, right, bottom, left) = margins.into_parts();
        let body_margins = WordBodyMargins::from_validated(
            lower_emu(top),
            lower_emu(right),
            lower_emu(bottom),
            lower_emu(left),
        );
        let (top, right, bottom, left) = wrap_margins.into_parts();
        let wrap_margins = WordWrapMargins::from_validated(
            lower_emu(top),
            lower_emu(right),
            lower_emu(bottom),
            lower_emu(left),
        );
        Some(WordTextbox::from_source(
            document_property_id,
            name,
            visible,
            behind_doc,
            lock_anchor,
            allow_overlap,
            z_index,
            match horizontal_relative_to {
                mir::WordHorizontalRelativeTo::Page => WordHorizontalRelativeTo::Page,
                mir::WordHorizontalRelativeTo::Margin => WordHorizontalRelativeTo::Margin,
                mir::WordHorizontalRelativeTo::Column => WordHorizontalRelativeTo::Column,
                mir::WordHorizontalRelativeTo::Character => WordHorizontalRelativeTo::Character,
            },
            lower_emu(x),
            match vertical_relative_to {
                mir::WordVerticalRelativeTo::Page => WordVerticalRelativeTo::Page,
                mir::WordVerticalRelativeTo::Margin => WordVerticalRelativeTo::Margin,
                mir::WordVerticalRelativeTo::Paragraph => WordVerticalRelativeTo::Paragraph,
                mir::WordVerticalRelativeTo::Line => WordVerticalRelativeTo::Line,
            },
            lower_emu(y),
            EmuSize::from_validated(lower_emu(width), lower_emu(height)),
            wrap,
            wrap_margins,
            body_margins,
            lock_position,
            lock_size,
            blocks,
            textbox_origin,
        ))
    }

    pub(super) fn lower_header_footer_references(
        references: [mir::StoryBinding; 3],
        handle_by_story: &[Option<HeaderFooterHandle>],
    ) -> [Option<HeaderFooterReference>; 3] {
        let mut lowered = [None; 3];
        for (index, reference) in references.into_iter().enumerate() {
            let mir::StoryBinding::Owned(story) = reference else {
                continue;
            };
            let slot = match index {
                0 => HeaderFooterSlot::Default,
                1 => HeaderFooterSlot::First,
                2 => HeaderFooterSlot::Even,
                _ => unreachable!("header/footer binding arrays have exactly three slots"),
            };
            lowered[index] = Some(HeaderFooterReference::new(
                slot,
                handle_by_story[story.index()]
                    .expect("every header/footer story must have a package handle"),
            ));
        }
        lowered
    }
}
