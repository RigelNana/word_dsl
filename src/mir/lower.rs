use indexmap::IndexMap;

use crate::asset::AssetStore;
use crate::diagnostic::Diagnostic;
use crate::hir;
use crate::source::{ParagraphSyntaxOrigin, SourceSpan};

mod inline;
mod numbering;
mod paragraph;
mod story;
mod table;

use super::{
    AlternativeText, Block, BookmarkCatalog, BookmarkSymbol, Comment, CommentAuthor,
    CommentCatalog, CorePropertiesPlan, Document, DrawingParagraph, Emu, EmuSize,
    HeaderFooterReferences, HeadingNumberingBinding, HyperlinkTarget, ImageFormat,
    ImageResourceCatalog, ImageResourceId, InlineDrawing, LanguageTag, MirBookmarkId, MirCommentId,
    MirMath, MirNoteId, MirRevisionId, Note, NoteCatalog, NoteKind, NoteReference,
    NumberingCatalog, NumberingDefinitionId, NumberingInstanceId, NumberingLevel,
    NumberingLevelOverride, NumberingReference, Paragraph, ParagraphProperties, PixelDimensions,
    PropertyText, RangeEvent, Revision, RevisionCatalog, RevisionKind, Run, RunProperties, Section,
    SectionBreakKind, SectionPropertiesPlan, Story, StoryArena, StoryKind, Table, TableCell,
    TableGrid, TableRow, Textbox, TocOptions, Twips, WordBaselineOffset, WordBaselinePosition,
    WordBorderSize, WordBorderSpace, WordBorderStyle, WordBreakClear, WordBreakKind,
    WordBuiltinParagraphStyleOverride, WordCharSpacing, WordCharacterStyle, WordCharacterStyleId,
    WordCharacterStyleProperties, WordChoiceItem, WordColor, WordColorIntent, WordColumnPlan,
    WordContentControl, WordContentControlAppearance, WordContentControlId, WordContentControlKind,
    WordContentControlLock, WordContentControlProperties, WordCustomXmlStore,
    WordCustomXmlStoreCatalog, WordCustomXmlStoreId, WordDataBinding, WordDocumentGrid,
    WordDocumentGridType, WordDocumentSettings, WordEmphasisMark, WordFieldPlan, WordFitText,
    WordFontFamilyIntent, WordFontFamilyPlan, WordFontScalePercent, WordFontSize,
    WordHighlightColor, WordHorizontalRelativeTo, WordHyperlink, WordHyphenation,
    WordImageAlignment, WordKerning, WordLineNumberCountBy, WordLineNumberRestart,
    WordLineNumberStart, WordLineNumbering, WordLineNumberingPlan, WordLineSpacing,
    WordMathSettings, WordNumberingAlignment, WordNumberingFormat, WordNumberingIndentation,
    WordNumberingLevel, WordNumberingLevelParts, WordNumberingRestart, WordNumberingSuffix,
    WordOutlineLevel, WordPageMargins, WordPageNumberFormat, WordPageNumberStart,
    WordPageNumberingPlan, WordPageOrientation, WordPagePlan, WordPageSize, WordParagraphAlignment,
    WordParagraphBorder, WordParagraphBorders, WordParagraphColor, WordParagraphDirection,
    WordParagraphFormat, WordParagraphIndentation, WordParagraphPagination, WordParagraphShading,
    WordParagraphSpacing, WordParagraphStyle, WordParagraphStyleBase, WordParagraphStyleId,
    WordParagraphStyleProperties, WordParagraphTypography, WordPunctuationCompression,
    WordReferenceMode, WordSeqFormat, WordShadingPattern, WordStyleCatalog, WordStyleFont,
    WordStyleRefTarget, WordSymbol, WordTabAlignment, WordTabLeader, WordTabStop,
    WordTableAlignment, WordTableBorders, WordTableCellBorders, WordTableCellFormat,
    WordTableCellMargins, WordTableCellVerticalAlignment, WordTableDirection, WordTableFormat,
    WordTableRowFormat, WordTableRowHeight, WordTextAlignment, WordTextDirection,
    WordTextboxBorder, WordTextboxFill, WordTextboxMargins, WordTextboxTextDirection,
    WordTextboxVerticalAlignment, WordTextboxWrap, WordTheme, WordUnderlineColor,
    WordUnderlineStyle, WordVerticalRelativeTo,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum ListKindKey {
    BuiltinUnordered,
    BuiltinOrdered,
    Named(hir::HirNumberingId),
    Custom,
}

#[derive(Clone, Copy)]
pub(super) struct ActiveMirList {
    pub(super) instance: NumberingInstanceId,
    pub(super) definition: NumberingDefinitionId,
    pub(super) kind: ListKindKey,
    pub(super) level: u8,
}

pub(super) struct FlowLowerContext<'a> {
    pub(super) resource_by_asset: &'a [Option<(ImageResourceId, PixelDimensions)>],
    pub(super) includes_headings: &'a mut bool,
    pub(super) has_math: &'a mut bool,
    pub(super) content_width_twips: u32,
    pub(super) hir_numberings: &'a hir::NumberingCatalog,
    pub(super) numbering: &'a mut NumberingCatalog,
    pub(super) story_lists: &'a mut IndexMap<hir::HirListId, ActiveMirList>,
    pub(super) flows: &'a mut [Option<hir::Flow>],
    pub(super) stories: &'a mut StoryArena,
    pub(super) next_fit_text_id: &'a mut u32,
    pub(super) diagnostics: &'a mut Vec<Diagnostic>,
}

pub(crate) struct HirLower {
    document: hir::Document,
}

impl HirLower {
    pub(crate) const fn new(document: hir::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower<S>(self, assets: &S) -> Result<Document, Vec<Diagnostic>>
    where
        S: AssetStore + ?Sized,
    {
        let hir::DocumentParts {
            sections: hir_sections,
            metadata,
            settings,
            theme,
            styles,
            numberings: hir_numberings,
            flows: hir_flows,
            regions: hir_regions,
            assets: hir_assets,
            notes: hir_notes,
            symbols,
            comments: hir_comments,
            revisions: hir_revisions,
            custom_xml: hir_custom_xml,
            origin,
            syntax,
        } = self.document.into_parts();
        let custom_xml = Self::lower_custom_xml_stores(hir_custom_xml);
        let core_properties = metadata.map(Self::lower_core_properties);
        let mut settings = settings.map(Self::lower_document_settings);
        let theme = theme.map(Self::lower_theme);
        let (normal_style, heading_styles, toc_styles, paragraph_styles, character_styles) =
            Self::lower_styles(styles);
        let bookmarks = BookmarkCatalog::new(
            symbols
                .into_bookmarks()
                .into_iter()
                .map(|bookmark| {
                    let (_, origin) = bookmark.into_parts();
                    BookmarkSymbol::new(origin)
                })
                .collect(),
        );
        let revisions = RevisionCatalog::new(
            hir_revisions
                .into_revisions()
                .into_iter()
                .map(|revision| {
                    let (kind, author, date, revision_origin) = revision.into_parts();
                    let lower_text = |text: hir::TextFragment| {
                        let (text, provenance, origin) = text.into_parts();
                        PropertyText::new(text, provenance, origin)
                    };
                    Revision::new(
                        match kind {
                            hir::RevisionKind::Insert => RevisionKind::Insert,
                            hir::RevisionKind::Delete => RevisionKind::Delete,
                        },
                        lower_text(author),
                        date.map(lower_text),
                        revision_origin,
                    )
                })
                .collect(),
        );
        let mut images = ImageResourceCatalog::new();
        let mut resource_by_asset = Vec::new();
        let mut diagnostics = Vec::new();
        for asset in hir_assets.into_assets() {
            let (source, asset_origin) = asset.into_parts();
            let resource = match assets.load(&source) {
                Ok(bytes) => match ImageFormat::detect_with_dimensions(&bytes) {
                    Some((format, dimensions)) => {
                        Some((images.register(bytes, format, asset_origin), dimensions))
                    }
                    None => {
                        diagnostics
                            .push(Diagnostic::unsupported_image_format(&source, asset_origin));
                        None
                    }
                },
                Err(error) => {
                    diagnostics.push(Diagnostic::asset_load_failed(
                        &source,
                        &error.to_string(),
                        asset_origin,
                    ));
                    None
                }
            };
            resource_by_asset.push(resource);
        }

        let mut flows: Vec<_> = hir_flows.into_flows().into_iter().map(Some).collect();
        let mut regions: Vec<_> = hir_regions.into_regions().into_iter().map(Some).collect();
        let mut includes_headings = false;
        let mut has_math = false;
        let mut numbering = NumberingCatalog::new();
        let mut stories = StoryArena::new(origin);
        let mut next_fit_text_id = 1_u32;
        let mut notes = NoteCatalog::new();
        for (index, note) in hir_notes.into_notes().into_iter().enumerate() {
            let (kind, content, note_origin) = note.into_parts();
            let (blocks, _) = flows[content.index()]
                .take()
                .expect("each HIR note flow must have exactly one owner")
                .into_parts();
            let mut note_lists = IndexMap::new();
            let mut context = FlowLowerContext {
                resource_by_asset: &resource_by_asset,
                includes_headings: &mut includes_headings,
                has_math: &mut has_math,
                content_width_twips: 9_360,
                hir_numberings: &hir_numberings,
                numbering: &mut numbering,
                story_lists: &mut note_lists,
                flows: &mut flows,
                stories: &mut stories,
                next_fit_text_id: &mut next_fit_text_id,
                diagnostics: &mut diagnostics,
            };
            let blocks = Self::lower_flow(blocks, &mut context, None);
            let (kind, story_kind) = match kind {
                hir::NoteKind::Footnote => (NoteKind::Footnote, StoryKind::Footnotes),
                hir::NoteKind::Endnote => (NoteKind::Endnote, StoryKind::Endnotes),
            };
            let story = stories.register(Story::new(story_kind, blocks, note_origin));
            let id = notes.register(Note::new(kind, story, note_origin));
            debug_assert_eq!(id, MirNoteId::from_index(index));
        }
        let mut comments = CommentCatalog::new();
        for (index, comment) in hir_comments.into_comments().into_iter().enumerate() {
            let (author, content, comment_origin) = comment.into_parts();
            let (name, initials) = author.into_parts();
            let (blocks, _) = flows[content.index()]
                .take()
                .expect("each HIR comment flow must have exactly one owner")
                .into_parts();
            let mut comment_lists = IndexMap::new();
            let mut context = FlowLowerContext {
                resource_by_asset: &resource_by_asset,
                includes_headings: &mut includes_headings,
                has_math: &mut has_math,
                content_width_twips: 9_360,
                hir_numberings: &hir_numberings,
                numbering: &mut numbering,
                story_lists: &mut comment_lists,
                flows: &mut flows,
                stories: &mut stories,
                next_fit_text_id: &mut next_fit_text_id,
                diagnostics: &mut diagnostics,
            };
            let blocks = Self::lower_flow(blocks, &mut context, None);
            let story = stories.register(Story::new(StoryKind::Comments, blocks, comment_origin));
            let id = comments.register(Comment::new(
                CommentAuthor::new(
                    Self::lower_property_text(name),
                    initials.map(Self::lower_property_text),
                ),
                story,
                comment_origin,
            ));
            debug_assert_eq!(id, MirCommentId::from_index(index));
        }
        let main_story = stories.main();
        let mut main_story_lists = IndexMap::new();
        let mut sections = Vec::with_capacity(hir_sections.len());
        let mut inherited_content_width = 9_360_u32;
        for section in hir_sections {
            let (content, format, header_footer, explicit, section_origin) = section.into_parts();
            let properties = explicit.then(|| Self::lower_section_properties(format));
            let section_width = properties.map_or(
                inherited_content_width,
                SectionPropertiesPlan::content_width_twips,
            );
            inherited_content_width = section_width;
            let (flow, _) = flows[content.index()]
                .take()
                .expect("each HIR flow must have exactly one owner")
                .into_parts();
            let main_blocks = {
                let mut context = FlowLowerContext {
                    resource_by_asset: &resource_by_asset,
                    includes_headings: &mut includes_headings,
                    has_math: &mut has_math,
                    content_width_twips: section_width,
                    hir_numberings: &hir_numberings,
                    numbering: &mut numbering,
                    story_lists: &mut main_story_lists,
                    flows: &mut flows,
                    stories: &mut stories,
                    next_fit_text_id: &mut next_fit_text_id,
                    diagnostics: &mut diagnostics,
                };
                Self::lower_flow(flow, &mut context, None)
            };
            let block_count = stories.append_main(main_blocks);
            let (headers, footers) = header_footer.into_parts();
            let mut references = HeaderFooterReferences::inherited();
            for (slot_index, binding) in headers.into_iter().enumerate() {
                let slot = Self::header_footer_slot(slot_index);
                if let Some(story) = Self::lower_region_story(
                    binding,
                    hir::HeaderFooterKind::Header,
                    slot,
                    &mut regions,
                    &mut flows,
                    &resource_by_asset,
                    &mut includes_headings,
                    &mut has_math,
                    section_width,
                    &hir_numberings,
                    &mut numbering,
                    &mut stories,
                    &mut next_fit_text_id,
                    &mut diagnostics,
                ) {
                    let story = stories.register(story);
                    references.bind_header(Self::mir_header_footer_slot(slot), story);
                }
            }
            for (slot_index, binding) in footers.into_iter().enumerate() {
                let slot = Self::header_footer_slot(slot_index);
                if let Some(story) = Self::lower_region_story(
                    binding,
                    hir::HeaderFooterKind::Footer,
                    slot,
                    &mut regions,
                    &mut flows,
                    &resource_by_asset,
                    &mut includes_headings,
                    &mut has_math,
                    section_width,
                    &hir_numberings,
                    &mut numbering,
                    &mut stories,
                    &mut next_fit_text_id,
                    &mut diagnostics,
                ) {
                    let story = stories.register(story);
                    references.bind_footer(Self::mir_header_footer_slot(slot), story);
                }
            }
            sections.push(Section::new(
                main_story,
                block_count,
                properties,
                references,
                section_origin,
            ));
        }

        if has_math {
            match &mut settings {
                Some(existing) => existing.ensure_default_math(),
                None => {
                    settings = Some(WordDocumentSettings::new(
                        None,
                        None,
                        None,
                        None,
                        None,
                        None,
                        Some(WordMathSettings::word_default()),
                        origin,
                    ));
                }
            }
        }

        if heading_styles.iter().any(Option::is_some) {
            includes_headings = true;
        }
        let heading_numbering = if includes_headings
            && let Some(def_id) = hir_numberings.heading_numbering()
            && let Some(definition) = hir_numberings.get(def_id)
        {
            let level_count = definition.levels().len() as u8;
            let (multilevel, levels) = Self::lower_named_numbering_levels(definition, true);
            let abstract_id = numbering.register_definition(multilevel, levels);
            let instance_id = numbering.register_instance(abstract_id, Vec::new());
            Some(HeadingNumberingBinding::new(instance_id, level_count))
        } else {
            None
        };

        if diagnostics.is_empty() {
            Ok(Document::new(super::DocumentParts {
                core_properties,
                settings,
                sections,
                stories,
                styles: WordStyleCatalog::new(
                    includes_headings,
                    heading_numbering,
                    theme,
                    normal_style,
                    heading_styles,
                    toc_styles,
                    paragraph_styles,
                    character_styles,
                ),
                numbering,
                images,
                notes,
                bookmarks,
                comments,
                revisions,
                custom_xml,
                origin,
                syntax,
            }))
        } else {
            Err(diagnostics)
        }
    }

    pub(super) fn lower_flow(
        hir_blocks: Vec<hir::Block>,
        context: &mut FlowLowerContext<'_>,
        active_list: Option<ActiveMirList>,
    ) -> Vec<Block> {
        let mut blocks = Vec::new();
        for block in hir_blocks {
            match block {
                hir::Block::Paragraph(paragraph) => {
                    let (content, role, style, direct, paragraph_origin, paragraph_syntax) =
                        paragraph.into_parts();
                    let properties = match role {
                        hir::ParagraphRole::Body => style
                            .map_or_else(ParagraphProperties::default, |style| {
                                ParagraphProperties::custom_style(Self::lower_style_id(style))
                            })
                            .with_direct(Self::lower_paragraph_format(direct)),
                        hir::ParagraphRole::Heading(level) => {
                            *context.includes_headings = true;
                            ParagraphProperties::heading(level.value())
                        }
                    };
                    blocks.push(Block::Paragraph(Self::lower_paragraph(
                        content,
                        properties,
                        paragraph_origin,
                        paragraph_syntax,
                        context,
                    )));
                }
                hir::Block::List(list) => {
                    Self::lower_list(list, context, active_list, &mut blocks);
                }
                hir::Block::Table(table) => {
                    if let Some(table) = Self::lower_table(table, context) {
                        blocks.push(Block::Table(table));
                    }
                }
                hir::Block::ContentControl(content_control) => {
                    let (properties, content, content_control_origin) =
                        content_control.into_parts();
                    let (content_blocks, _) = context.flows[content.index()]
                        .take()
                        .expect("each HIR content control flow must have exactly one owner")
                        .into_parts();
                    let content_blocks = Self::lower_flow(content_blocks, context, None);
                    blocks.push(Block::ContentControl(WordContentControl::new(
                        Self::lower_content_control_properties(properties),
                        content_blocks,
                        content_control_origin,
                    )));
                }
                hir::Block::Figure(figure) => {
                    let (asset, size, alt_text, alignment, keep_with_next, figure_origin) =
                        figure.into_parts();
                    let Some((resource, pixels)) = context
                        .resource_by_asset
                        .get(asset.index())
                        .copied()
                        .flatten()
                    else {
                        continue;
                    };
                    let Some(extent) = Self::resolve_image_extent(
                        size,
                        pixels,
                        figure_origin,
                        context.diagnostics,
                    ) else {
                        continue;
                    };
                    let (text, provenance, text_origin) = alt_text.into_parts();
                    let alignment = alignment.map(|alignment| match alignment {
                        hir::ImageAlignment::Left => WordImageAlignment::Left,
                        hir::ImageAlignment::Center => WordImageAlignment::Center,
                        hir::ImageAlignment::Right => WordImageAlignment::Right,
                    });
                    blocks.push(Block::Drawing(DrawingParagraph::new(
                        resource,
                        extent,
                        AlternativeText::new(text, provenance, text_origin),
                        alignment,
                        keep_with_next,
                        figure_origin,
                    )));
                }
                hir::Block::Textbox(textbox) => {
                    let (
                        width,
                        height,
                        x,
                        y,
                        horizontal_relative_to,
                        vertical_relative_to,
                        wrap,
                        margins,
                        wrap_margins,
                        text_direction,
                        vertical_alignment,
                        fill,
                        border,
                        z_index,
                        allow_overlap,
                        lock_anchor,
                        lock_position,
                        lock_size,
                        visible,
                        name,
                        content,
                        textbox_origin,
                    ) = textbox.into_parts();
                    let (content_blocks, _) = context.flows[content.index()]
                        .take()
                        .expect("each HIR textbox flow must have exactly one owner")
                        .into_parts();
                    let mut textbox_lists = IndexMap::new();
                    let content_blocks = {
                        let mut textbox_context = FlowLowerContext {
                            resource_by_asset: context.resource_by_asset,
                            includes_headings: context.includes_headings,
                            has_math: context.has_math,
                            content_width_twips: context.content_width_twips,
                            hir_numberings: context.hir_numberings,
                            numbering: context.numbering,
                            story_lists: &mut textbox_lists,
                            flows: context.flows,
                            stories: context.stories,
                            next_fit_text_id: context.next_fit_text_id,
                            diagnostics: context.diagnostics,
                        };
                        Self::lower_flow(content_blocks, &mut textbox_context, None)
                    };
                    let story = context.stories.register(Story::new(
                        StoryKind::TextBox,
                        content_blocks,
                        textbox_origin,
                    ));
                    let (x_negative, x_length) = x.into_parts();
                    let (y_negative, y_length) = y.into_parts();
                    let lower_margins = |margins: hir::TextboxMargins| {
                        let (top, right, bottom, left) = margins.into_parts();
                        WordTextboxMargins::new(
                            Self::lower_emu(top),
                            Self::lower_emu(right),
                            Self::lower_emu(bottom),
                            Self::lower_emu(left),
                        )
                    };
                    let margins = match margins {
                        Some(margins) => lower_margins(margins),
                        None => WordTextboxMargins::word_default(),
                    };
                    let signed_emu = |negative: bool, length: hir::Length| {
                        let value = Self::lower_emu(length);
                        if negative {
                            Emu::from_rounded(-value.value())
                        } else {
                            value
                        }
                    };
                    blocks.push(Block::Textbox(Textbox::new(
                        EmuSize::new(Self::lower_emu(width), Self::lower_emu(height)),
                        signed_emu(x_negative, x_length),
                        signed_emu(y_negative, y_length),
                        match horizontal_relative_to {
                            hir::TextboxHorizontalRelativeTo::Page => {
                                WordHorizontalRelativeTo::Page
                            }
                            hir::TextboxHorizontalRelativeTo::Margin => {
                                WordHorizontalRelativeTo::Margin
                            }
                            hir::TextboxHorizontalRelativeTo::Column => {
                                WordHorizontalRelativeTo::Column
                            }
                            hir::TextboxHorizontalRelativeTo::Character => {
                                WordHorizontalRelativeTo::Character
                            }
                        },
                        match vertical_relative_to {
                            hir::TextboxVerticalRelativeTo::Page => WordVerticalRelativeTo::Page,
                            hir::TextboxVerticalRelativeTo::Margin => {
                                WordVerticalRelativeTo::Margin
                            }
                            hir::TextboxVerticalRelativeTo::Paragraph => {
                                WordVerticalRelativeTo::Paragraph
                            }
                            hir::TextboxVerticalRelativeTo::Line => WordVerticalRelativeTo::Line,
                        },
                        match wrap {
                            hir::TextboxWrap::None => WordTextboxWrap::None,
                            hir::TextboxWrap::Square => WordTextboxWrap::Square,
                            hir::TextboxWrap::Tight => WordTextboxWrap::Tight,
                            hir::TextboxWrap::Through => WordTextboxWrap::Through,
                            hir::TextboxWrap::TopAndBottom => WordTextboxWrap::TopAndBottom,
                            hir::TextboxWrap::BehindText => WordTextboxWrap::BehindText,
                            hir::TextboxWrap::InFrontOfText => WordTextboxWrap::InFrontOfText,
                        },
                        margins,
                        lower_margins(wrap_margins),
                        text_direction.map(|value| match value {
                            hir::TextboxTextDirection::Horizontal => {
                                WordTextboxTextDirection::Horizontal
                            }
                            hir::TextboxTextDirection::VerticalRotated => {
                                WordTextboxTextDirection::VerticalRotated
                            }
                            hir::TextboxTextDirection::Vertical => {
                                WordTextboxTextDirection::Vertical
                            }
                            hir::TextboxTextDirection::BottomToTop => {
                                WordTextboxTextDirection::BottomToTop
                            }
                        }),
                        vertical_alignment.map(|value| match value {
                            hir::TextboxVerticalAlignment::Top => WordTextboxVerticalAlignment::Top,
                            hir::TextboxVerticalAlignment::Center => {
                                WordTextboxVerticalAlignment::Center
                            }
                            hir::TextboxVerticalAlignment::Bottom => {
                                WordTextboxVerticalAlignment::Bottom
                            }
                        }),
                        match fill {
                            hir::TextboxFill::None => WordTextboxFill::None,
                            hir::TextboxFill::Solid(color) => {
                                WordTextboxFill::Solid(WordColor::from_validated(color.value()))
                            }
                        },
                        match border {
                            hir::TextboxBorder::None => WordTextboxBorder::None,
                            hir::TextboxBorder::Solid { color, width } => {
                                WordTextboxBorder::Solid {
                                    color: WordColor::from_validated(color.value()),
                                    width: Self::lower_emu(width),
                                }
                            }
                        },
                        z_index,
                        allow_overlap,
                        lock_anchor,
                        lock_position,
                        lock_size,
                        visible,
                        name,
                        story,
                        textbox_origin,
                    )));
                }
                hir::Block::Math(math) => {
                    *context.has_math = true;
                    let (
                        expression,
                        alignment,
                        number,
                        label,
                        style,
                        spacing,
                        font_size,
                        color,
                        math_origin,
                    ) = math.into_parts();
                    let font_size =
                        font_size.map(|s| WordFontSize::from_validated(s.half_points()));
                    let color = color.map(|c| WordColor::from_validated(c.value()));
                    let (before, before_lines, after, after_lines, line) = spacing.into_parts();
                    let line = line.or_else(|| {
                        style.is_none().then_some(hir::LineSpacing::Multiple {
                            numerator: 1,
                            denominator: 1,
                        })
                    });
                    let mir_spacing =
                        Self::lower_paragraph_spacing(hir::ParagraphSpacing::from_validated(
                            before,
                            before_lines,
                            after,
                            after_lines,
                            line,
                        ));
                    let mir_label = label.map(|id| MirBookmarkId::from_index(id.index()));

                    let (runs, range_events, direct_format) = match number {
                        hir::MathNumber::Literal(number_fragment) => {
                            let (num_text, num_prov, num_origin) = number_fragment.into_parts();
                            let center_pos = Twips::from_rounded(context.content_width_twips / 2);
                            let right_pos = Twips::from_rounded(context.content_width_twips);
                            let tabs = vec![
                                WordTabStop::new(
                                    center_pos,
                                    WordTabAlignment::Center,
                                    WordTabLeader::None,
                                ),
                                WordTabStop::new(
                                    right_pos,
                                    WordTabAlignment::End,
                                    WordTabLeader::None,
                                ),
                            ];
                            let indentation = WordParagraphIndentation::new(
                                None,
                                None,
                                None,
                                None,
                                Some(Twips::from_rounded(0)),
                                None,
                                None,
                                None,
                            );
                            let format = WordParagraphFormat::new(
                                Some(WordParagraphAlignment::Left),
                                None,
                                None,
                                None,
                                indentation,
                                mir_spacing,
                                WordParagraphPagination::default(),
                                WordParagraphTypography::default(),
                                WordParagraphBorders::default(),
                                None,
                                tabs,
                            );
                            let runs = vec![
                                Run::tab(RunProperties::default(), Some(math_origin)),
                                Run::math(
                                    MirMath::new(
                                        expression, true, false, alignment, font_size, color,
                                    ),
                                    RunProperties::default(),
                                    Some(math_origin),
                                ),
                                Run::tab(RunProperties::default(), Some(math_origin)),
                                Run::new(num_text, RunProperties::default(), num_prov, num_origin),
                            ];
                            let events = mir_label.map_or_else(Vec::new, |bookmark| {
                                vec![
                                    RangeEvent::bookmark_start(3, bookmark, math_origin),
                                    RangeEvent::bookmark_end(4, bookmark, math_origin),
                                ]
                            });
                            (runs, events, format)
                        }
                        hir::MathNumber::Sequence(number_inlines) => {
                            let center_pos = Twips::from_rounded(context.content_width_twips / 2);
                            let right_pos = Twips::from_rounded(context.content_width_twips);
                            let tabs = vec![
                                WordTabStop::new(
                                    center_pos,
                                    WordTabAlignment::Center,
                                    WordTabLeader::None,
                                ),
                                WordTabStop::new(
                                    right_pos,
                                    WordTabAlignment::End,
                                    WordTabLeader::None,
                                ),
                            ];
                            let indentation = WordParagraphIndentation::new(
                                None,
                                None,
                                None,
                                None,
                                Some(Twips::from_rounded(0)),
                                None,
                                None,
                                None,
                            );
                            let format = WordParagraphFormat::new(
                                Some(WordParagraphAlignment::Left),
                                None,
                                None,
                                None,
                                indentation,
                                mir_spacing,
                                WordParagraphPagination::default(),
                                WordParagraphTypography::default(),
                                WordParagraphBorders::default(),
                                None,
                                tabs,
                            );
                            let (num_runs, num_events) =
                                Self::lower_math_number_sequence(number_inlines, context);
                            let mut runs = Vec::with_capacity(3 + num_runs.len());
                            runs.push(Run::tab(RunProperties::default(), Some(math_origin)));
                            runs.push(Run::math(
                                MirMath::new(expression, true, false, alignment, font_size, color),
                                RunProperties::default(),
                                Some(math_origin),
                            ));
                            runs.push(Run::tab(RunProperties::default(), Some(math_origin)));
                            let num_start = runs.len();
                            runs.extend(num_runs);
                            let num_end = runs.len();
                            let mut events = Vec::new();
                            if let Some(bookmark) = mir_label {
                                events.push(RangeEvent::bookmark_start(
                                    num_start,
                                    bookmark,
                                    math_origin,
                                ));
                            }
                            for event in num_events {
                                let (boundary, kind, event_origin) = event.into_parts();
                                events.push(RangeEvent::new(
                                    num_start + boundary,
                                    kind,
                                    event_origin,
                                ));
                            }
                            if let Some(bookmark) = mir_label {
                                events.push(RangeEvent::bookmark_end(
                                    num_end,
                                    bookmark,
                                    math_origin,
                                ));
                            }
                            (runs, events, format)
                        }
                        hir::MathNumber::None => {
                            let indentation = if style.is_none() {
                                WordParagraphIndentation::new(
                                    None,
                                    None,
                                    None,
                                    None,
                                    Some(Twips::from_rounded(0)),
                                    None,
                                    None,
                                    None,
                                )
                            } else {
                                WordParagraphIndentation::default()
                            };
                            let format = WordParagraphFormat::new(
                                None,
                                None,
                                None,
                                None,
                                indentation,
                                mir_spacing,
                                WordParagraphPagination::default(),
                                WordParagraphTypography::default(),
                                WordParagraphBorders::default(),
                                None,
                                Vec::new(),
                            );
                            let runs = vec![Run::math(
                                MirMath::new(expression, true, true, alignment, font_size, color),
                                RunProperties::default(),
                                Some(math_origin),
                            )];
                            let events = mir_label.map_or_else(Vec::new, |bookmark| {
                                vec![
                                    RangeEvent::bookmark_start(0, bookmark, math_origin),
                                    RangeEvent::bookmark_end(1, bookmark, math_origin),
                                ]
                            });
                            (runs, events, format)
                        }
                    };
                    let properties = style
                        .map_or_else(ParagraphProperties::default, |style| {
                            ParagraphProperties::custom_style(Self::lower_style_id(style))
                        })
                        .with_direct(direct_format);
                    blocks.push(Block::Paragraph(Paragraph::new(
                        runs,
                        range_events,
                        properties,
                        math_origin,
                        ParagraphSyntaxOrigin::Explicit,
                    )));
                }
                hir::Block::TableOfContents(toc) => {
                    let (target, include_page_numbers, hyperlinks, toc_origin) = toc.into_parts();
                    let field = match target {
                        hir::TocTarget::Outline(levels) => {
                            let (level_start, level_end) = levels.into_parts();
                            WordFieldPlan::table_of_contents(
                                TocOptions::from_validated(
                                    level_start,
                                    level_end,
                                    include_page_numbers,
                                    hyperlinks,
                                ),
                                toc_origin,
                            )
                        }
                        hir::TocTarget::Sequence(sequence) => WordFieldPlan::list_of_captions(
                            sequence,
                            include_page_numbers,
                            hyperlinks,
                            toc_origin,
                        ),
                    };
                    blocks.push(Block::Paragraph(Paragraph::new(
                        vec![Run::field(
                            field,
                            RunProperties::default(),
                            Some(toc_origin),
                        )],
                        Vec::new(),
                        ParagraphProperties::default(),
                        toc_origin,
                        ParagraphSyntaxOrigin::TableOfContents,
                    )));
                }
                hir::Block::Break { kind, origin } => {
                    let break_kind = match kind {
                        hir::BlockBreakKind::Page => WordBreakKind::Page,
                        hir::BlockBreakKind::Column => WordBreakKind::Column,
                    };
                    blocks.push(Block::Paragraph(Paragraph::new(
                        vec![Run::break_run(
                            break_kind,
                            RunProperties::default(),
                            Some(origin),
                        )],
                        Vec::new(),
                        ParagraphProperties::default(),
                        origin,
                        ParagraphSyntaxOrigin::Break,
                    )));
                }
            }
        }
        blocks
    }

    fn lower_section_properties(format: hir::SectionFormat) -> SectionPropertiesPlan {
        let (
            page,
            columns,
            line_numbering,
            break_type,
            page_numbering,
            doc_grid,
            different_first_page,
        ) = format.into_parts();
        let page = match page {
            hir::PageIntent::ConsumerDefault => None,
            hir::PageIntent::Explicit(page) => {
                let hir::PageSetupParts {
                    size,
                    orientation,
                    margins,
                    header_distance,
                    footer_distance,
                    gutter,
                    mirror_margins,
                } = page.into_parts();
                let orientation = orientation.map(|value| match value {
                    hir::PageOrientation::Portrait => WordPageOrientation::Portrait,
                    hir::PageOrientation::Landscape => WordPageOrientation::Landscape,
                });
                let size = match size {
                    hir::PageSize::Preset(preset) => {
                        let (width, height) = match preset {
                            hir::PageSizePreset::A3 => (16_838, 23_811),
                            hir::PageSizePreset::A4 => (11_906, 16_838),
                            hir::PageSizePreset::A5 => (8_391, 11_906),
                            hir::PageSizePreset::Letter => (12_240, 15_840),
                            hir::PageSizePreset::Legal => (12_240, 20_160),
                            hir::PageSizePreset::Tabloid => (15_840, 24_480),
                        };
                        let (width, height) = if orientation == Some(WordPageOrientation::Landscape)
                        {
                            (height, width)
                        } else {
                            (width, height)
                        };
                        WordPageSize::new(
                            Twips::from_rounded(width),
                            Twips::from_rounded(height),
                            orientation,
                        )
                    }
                    hir::PageSize::Custom { width, height } => WordPageSize::new(
                        Self::lower_twips(width),
                        Self::lower_twips(height),
                        orientation,
                    ),
                };
                let (top, right, bottom, left) = margins.into_parts();
                Some(WordPagePlan::new(
                    size,
                    WordPageMargins::new(
                        Self::lower_nonnegative_twips(top),
                        Self::lower_nonnegative_twips(right),
                        Self::lower_nonnegative_twips(bottom),
                        Self::lower_nonnegative_twips(left),
                        Self::lower_nonnegative_twips(header_distance),
                        Self::lower_nonnegative_twips(footer_distance),
                        Self::lower_nonnegative_twips(gutter),
                    ),
                    mirror_margins,
                ))
            }
        };
        let columns = columns.map(|columns| {
            let (count, spacing, separator) = columns.into_parts();
            WordColumnPlan::from_validated(
                count.value(),
                spacing.map(Self::lower_nonnegative_twips),
                separator,
            )
        });
        let line_numbering = line_numbering.map(|line_numbering| {
            let (count_by, start, restart, distance) = line_numbering.into_parts();
            WordLineNumberingPlan::new(
                WordLineNumberCountBy::from_validated(count_by.value()),
                WordLineNumberStart::from_validated(start.value()),
                match restart {
                    hir::LineNumberRestart::Continuous => WordLineNumberRestart::Continuous,
                    hir::LineNumberRestart::Page => WordLineNumberRestart::Page,
                    hir::LineNumberRestart::Section => WordLineNumberRestart::Section,
                },
                distance.map(Self::lower_nonnegative_twips),
            )
        });
        let page_numbering = page_numbering.map(|page_numbering| {
            let (format, start) = page_numbering.into_parts();
            WordPageNumberingPlan::new(
                format.map(|format| match format {
                    hir::PageNumberFormat::Decimal => WordPageNumberFormat::Decimal,
                    hir::PageNumberFormat::UpperRoman => WordPageNumberFormat::UpperRoman,
                    hir::PageNumberFormat::LowerRoman => WordPageNumberFormat::LowerRoman,
                    hir::PageNumberFormat::UpperLetter => WordPageNumberFormat::UpperLetter,
                    hir::PageNumberFormat::LowerLetter => WordPageNumberFormat::LowerLetter,
                }),
                start.map(|start| WordPageNumberStart::from_validated(start.value())),
            )
        });
        let break_type = break_type.map(|break_type| match break_type {
            hir::SectionBreakType::NextPage => SectionBreakKind::NextPage,
            hir::SectionBreakType::Continuous => SectionBreakKind::Continuous,
            hir::SectionBreakType::EvenPage => SectionBreakKind::EvenPage,
            hir::SectionBreakType::OddPage => SectionBreakKind::OddPage,
        });
        let doc_grid = doc_grid.map(|doc_grid| {
            let (grid_type, line_pitch, char_space) = doc_grid.into_parts();
            WordDocumentGrid::new(
                grid_type.map(|grid_type| match grid_type {
                    hir::DocumentGridType::Default => WordDocumentGridType::Default,
                    hir::DocumentGridType::Lines => WordDocumentGridType::Lines,
                    hir::DocumentGridType::LinesAndChars => WordDocumentGridType::LinesAndChars,
                    hir::DocumentGridType::SnapToChars => WordDocumentGridType::SnapToChars,
                }),
                line_pitch.map(Self::lower_twips),
                char_space,
            )
        });
        SectionPropertiesPlan::new(
            page,
            columns,
            line_numbering,
            page_numbering,
            break_type,
            doc_grid,
            different_first_page,
        )
    }

    fn lower_theme(theme: hir::Theme) -> WordTheme {
        let (major, minor, primary, text, origin) = theme.into_parts();
        WordTheme::new(
            Self::lower_property_text(major),
            Self::lower_property_text(minor),
            WordColor::from_validated(primary.value()),
            WordColor::from_validated(text.value()),
            origin,
        )
    }

    #[allow(clippy::type_complexity)]
    fn lower_styles(
        styles: hir::StyleCatalog,
    ) -> (
        Option<WordBuiltinParagraphStyleOverride>,
        [Option<WordBuiltinParagraphStyleOverride>; 9],
        [Option<WordBuiltinParagraphStyleOverride>; 9],
        Vec<WordParagraphStyle>,
        Vec<WordCharacterStyle>,
    ) {
        let (source_normal, source_headings, source_tocs, source_paragraphs, source_characters) =
            styles.into_parts();
        let normal_style = source_normal.map(|style| {
            let (properties, origin) = style.into_parts();
            WordBuiltinParagraphStyleOverride::new(Self::lower_style_properties(properties), origin)
        });
        let heading_styles = source_headings.map(|entry| {
            entry.map(|style| {
                let (properties, origin) = style.into_parts();
                WordBuiltinParagraphStyleOverride::new(
                    Self::lower_style_properties(properties),
                    origin,
                )
            })
        });
        let toc_styles = source_tocs.map(|entry| {
            entry.map(|style| {
                let (properties, origin) = style.into_parts();
                WordBuiltinParagraphStyleOverride::new(
                    Self::lower_style_properties(properties),
                    origin,
                )
            })
        });
        let paragraph_styles = source_paragraphs
            .into_iter()
            .enumerate()
            .map(|(index, style)| {
                let (name, based_on, properties, origin) = style.into_parts();
                let based_on = match based_on {
                    hir::ParagraphStyleBase::Normal => WordParagraphStyleBase::Normal,
                };
                WordParagraphStyle::new(
                    WordParagraphStyleId::from_validated(index as u32),
                    name,
                    based_on,
                    Self::lower_style_properties(properties),
                    origin,
                )
            })
            .collect();
        let character_styles = source_characters
            .into_iter()
            .enumerate()
            .map(|(index, style)| {
                let (name, properties, origin) = style.into_parts();
                WordCharacterStyle::new(
                    WordCharacterStyleId::from_validated(index as u32),
                    name,
                    Self::lower_character_style_properties(properties),
                    origin,
                )
            })
            .collect();
        (
            normal_style,
            heading_styles,
            toc_styles,
            paragraph_styles,
            character_styles,
        )
    }

    fn lower_character_style_properties(
        properties: hir::CharacterStyleProperties,
    ) -> WordCharacterStyleProperties {
        let (font, color) = properties.into_parts();
        WordCharacterStyleProperties::new(
            Self::lower_style_font(font),
            color.map(|color| match color {
                hir::ColorIntent::Rgb(value) => {
                    WordColorIntent::Rgb(WordColor::from_validated(value.value()))
                }
                hir::ColorIntent::ThemePrimary => WordColorIntent::ThemePrimary,
            }),
        )
    }

    fn lower_style_properties(
        properties: hir::ParagraphStyleProperties,
    ) -> WordParagraphStyleProperties {
        let (font, color, paragraph) = properties.into_parts();
        let font = Self::lower_style_font(font);
        let color = color.map(|color| match color {
            hir::ColorIntent::Rgb(value) => {
                WordColorIntent::Rgb(WordColor::from_validated(value.value()))
            }
            hir::ColorIntent::ThemePrimary => WordColorIntent::ThemePrimary,
        });
        WordParagraphStyleProperties::new(font, color, Self::lower_paragraph_format(paragraph))
    }

    fn lower_style_font(font: hir::FontProperties) -> WordStyleFont {
        let (
            family,
            size,
            bold,
            italic,
            underline,
            baseline,
            strikethrough,
            emphasis_mark,
            scale,
            spacing,
            position,
            double_strikethrough,
            all_caps,
            small_caps,
            outline,
            shadow,
            emboss,
            imprint,
            hidden,
            kerning,
            underline_color,
            highlight,
            fit_width,
        ) = font.into_parts();
        let family = family.map(|family| {
            let (ascii, high_ansi, east_asia, complex_script) = family.into_parts();
            WordFontFamilyPlan::new((
                ascii.map(|intent| match intent {
                    hir::FontFamilyIntent::Literal(value) => {
                        WordFontFamilyIntent::Literal(Self::lower_property_text(value))
                    }
                    hir::FontFamilyIntent::ThemeMajor => WordFontFamilyIntent::ThemeMajor,
                    hir::FontFamilyIntent::ThemeMinor => WordFontFamilyIntent::ThemeMinor,
                }),
                high_ansi.map(|intent| match intent {
                    hir::FontFamilyIntent::Literal(value) => {
                        WordFontFamilyIntent::Literal(Self::lower_property_text(value))
                    }
                    hir::FontFamilyIntent::ThemeMajor => WordFontFamilyIntent::ThemeMajor,
                    hir::FontFamilyIntent::ThemeMinor => WordFontFamilyIntent::ThemeMinor,
                }),
                east_asia.map(|intent| match intent {
                    hir::FontFamilyIntent::Literal(value) => {
                        WordFontFamilyIntent::Literal(Self::lower_property_text(value))
                    }
                    hir::FontFamilyIntent::ThemeMajor => WordFontFamilyIntent::ThemeMajor,
                    hir::FontFamilyIntent::ThemeMinor => WordFontFamilyIntent::ThemeMinor,
                }),
                complex_script.map(|intent| match intent {
                    hir::FontFamilyIntent::Literal(value) => {
                        WordFontFamilyIntent::Literal(Self::lower_property_text(value))
                    }
                    hir::FontFamilyIntent::ThemeMajor => WordFontFamilyIntent::ThemeMajor,
                    hir::FontFamilyIntent::ThemeMinor => WordFontFamilyIntent::ThemeMinor,
                }),
            ))
        });
        let underline = underline.map(|value| match value {
            hir::UnderlineStyle::None => WordUnderlineStyle::None,
            hir::UnderlineStyle::Single => WordUnderlineStyle::Single,
            hir::UnderlineStyle::Words => WordUnderlineStyle::Words,
            hir::UnderlineStyle::Double => WordUnderlineStyle::Double,
            hir::UnderlineStyle::Thick => WordUnderlineStyle::Thick,
            hir::UnderlineStyle::Dotted => WordUnderlineStyle::Dotted,
            hir::UnderlineStyle::DottedHeavy => WordUnderlineStyle::DottedHeavy,
            hir::UnderlineStyle::Dash => WordUnderlineStyle::Dash,
            hir::UnderlineStyle::DashedHeavy => WordUnderlineStyle::DashedHeavy,
            hir::UnderlineStyle::DashLong => WordUnderlineStyle::DashLong,
            hir::UnderlineStyle::DashLongHeavy => WordUnderlineStyle::DashLongHeavy,
            hir::UnderlineStyle::DotDash => WordUnderlineStyle::DotDash,
            hir::UnderlineStyle::DashDotHeavy => WordUnderlineStyle::DashDotHeavy,
            hir::UnderlineStyle::DotDotDash => WordUnderlineStyle::DotDotDash,
            hir::UnderlineStyle::DashDotDotHeavy => WordUnderlineStyle::DashDotDotHeavy,
            hir::UnderlineStyle::Wave => WordUnderlineStyle::Wave,
            hir::UnderlineStyle::WavyHeavy => WordUnderlineStyle::WavyHeavy,
            hir::UnderlineStyle::WavyDouble => WordUnderlineStyle::WavyDouble,
        });
        let baseline = baseline.map(|value| match value {
            hir::BaselinePosition::Normal => WordBaselinePosition::Normal,
            hir::BaselinePosition::Superscript => WordBaselinePosition::Superscript,
            hir::BaselinePosition::Subscript => WordBaselinePosition::Subscript,
        });
        let emphasis_mark = emphasis_mark.map(|value| match value {
            hir::EmphasisMark::None => WordEmphasisMark::None,
            hir::EmphasisMark::Dot => WordEmphasisMark::Dot,
            hir::EmphasisMark::Comma => WordEmphasisMark::Comma,
            hir::EmphasisMark::Circle => WordEmphasisMark::Circle,
            hir::EmphasisMark::UnderDot => WordEmphasisMark::UnderDot,
        });
        let underline_color = underline_color.map(|value| match value {
            hir::UnderlineColor::Auto => WordUnderlineColor::Auto,
            hir::UnderlineColor::Rgb(value) => {
                WordUnderlineColor::Rgb(WordColor::from_validated(value.value()))
            }
        });
        let highlight = highlight.map(|value| match value {
            hir::HighlightColor::None => WordHighlightColor::None,
            hir::HighlightColor::Black => WordHighlightColor::Black,
            hir::HighlightColor::Blue => WordHighlightColor::Blue,
            hir::HighlightColor::Cyan => WordHighlightColor::Cyan,
            hir::HighlightColor::Green => WordHighlightColor::Green,
            hir::HighlightColor::Magenta => WordHighlightColor::Magenta,
            hir::HighlightColor::Red => WordHighlightColor::Red,
            hir::HighlightColor::Yellow => WordHighlightColor::Yellow,
            hir::HighlightColor::White => WordHighlightColor::White,
            hir::HighlightColor::DarkBlue => WordHighlightColor::DarkBlue,
            hir::HighlightColor::DarkCyan => WordHighlightColor::DarkCyan,
            hir::HighlightColor::DarkGreen => WordHighlightColor::DarkGreen,
            hir::HighlightColor::DarkMagenta => WordHighlightColor::DarkMagenta,
            hir::HighlightColor::DarkRed => WordHighlightColor::DarkRed,
            hir::HighlightColor::DarkYellow => WordHighlightColor::DarkYellow,
            hir::HighlightColor::DarkGray => WordHighlightColor::DarkGray,
            hir::HighlightColor::LightGray => WordHighlightColor::LightGray,
        });
        WordStyleFont::new((
            family,
            size.map(|value| WordFontSize::from_validated(value.half_points())),
            bold,
            italic,
            underline,
            baseline,
            strikethrough,
            emphasis_mark,
            scale.map(|value| WordFontScalePercent::from_validated(value.percent())),
            spacing.map(|value| WordCharSpacing::from_validated(value.twips())),
            position.map(|value| WordBaselineOffset::from_validated(value.half_points())),
            double_strikethrough,
            all_caps,
            small_caps,
            outline,
            shadow,
            emboss,
            imprint,
            hidden,
            kerning.map(|value| WordKerning::from_validated(value.half_points())),
            underline_color,
            highlight,
            fit_width.map(|value| WordFitText::from_validated(value.twips(), None)),
        ))
    }

    fn lower_style_id(id: hir::ParagraphStyleId) -> WordParagraphStyleId {
        WordParagraphStyleId::from_validated(id.value())
    }

    fn lower_core_properties(metadata: hir::Metadata) -> CorePropertiesPlan {
        let (title, authors, language, origin) = metadata.into_parts();
        let title = title.map(Self::lower_property_text);
        let authors = authors.into_iter().map(Self::lower_property_text).collect();
        let language = language.map(|language| {
            LanguageTag::from_validated(Self::lower_property_text(language.into_value()))
        });
        CorePropertiesPlan::new(title, authors, language, origin)
    }

    fn lower_document_settings(settings: hir::DocumentSettings) -> WordDocumentSettings {
        let (
            punctuation_compression,
            punctuation_kerning,
            east_asia_layout,
            default_tab_stop,
            latin_language,
            east_asia_language,
            math,
            origin,
        ) = settings.into_parts();
        let punctuation_compression = punctuation_compression.map(|value| match value {
            hir::PunctuationCompression::None => WordPunctuationCompression::None,
            hir::PunctuationCompression::Compress => WordPunctuationCompression::Compress,
            hir::PunctuationCompression::CompressAndKana => {
                WordPunctuationCompression::CompressAndKana
            }
        });
        let default_tab_stop = default_tab_stop.map(Self::lower_twips);
        let lower_language = |language: hir::LanguageTag| {
            LanguageTag::from_validated(Self::lower_property_text(language.into_value()))
        };
        let math = math.map(|m| WordMathSettings {
            font: m.font.map(Self::lower_property_text),
            break_binary: m.break_binary,
            break_binary_sub: m.break_binary_sub,
            small_frac: m.small_frac,
            display_defaults: m.display_defaults,
            left_margin: m.left_margin.map(Self::lower_nonnegative_twips),
            right_margin: m.right_margin.map(Self::lower_nonnegative_twips),
            default_alignment: m.default_alignment,
            wrap_indent: m.wrap_indent.map(Self::lower_nonnegative_twips),
            integral_limits: m.integral_limits,
            nary_limits: m.nary_limits,
        });
        WordDocumentSettings::new(
            punctuation_compression,
            punctuation_kerning,
            east_asia_layout,
            default_tab_stop,
            latin_language.map(lower_language),
            east_asia_language.map(lower_language),
            math,
            origin,
        )
    }

    fn lower_property_text(value: hir::TextFragment) -> PropertyText {
        let (text, provenance, origin) = value.into_parts();
        PropertyText::new(text, provenance, origin)
    }

    fn lower_custom_xml_stores(catalog: hir::CustomXmlCatalog) -> WordCustomXmlStoreCatalog {
        let mut stores = WordCustomXmlStoreCatalog::new();
        for store in catalog.into_stores() {
            let (item_id, xml, schemas, origin) = store.into_parts();
            let xml = xml.into_parts();
            stores.register(WordCustomXmlStore::new(item_id, xml, schemas, origin));
        }
        stores
    }

    fn lower_content_control_properties(
        properties: hir::ContentControlProperties,
    ) -> WordContentControlProperties {
        let (id, alias, tag, lock, placeholder, temporary, appearance, color, binding, kind) =
            properties.into_parts();
        WordContentControlProperties::new(
            WordContentControlId::from_validated(id),
            alias,
            tag,
            match lock {
                hir::ContentControlLock::Unlocked => WordContentControlLock::Unlocked,
                hir::ContentControlLock::Content => WordContentControlLock::Content,
                hir::ContentControlLock::Control => WordContentControlLock::Control,
                hir::ContentControlLock::Both => WordContentControlLock::Both,
            },
            placeholder,
            temporary,
            appearance.map(|appearance| match appearance {
                hir::ContentControlAppearance::BoundingBox => {
                    WordContentControlAppearance::BoundingBox
                }
                hir::ContentControlAppearance::Tags => WordContentControlAppearance::Tags,
                hir::ContentControlAppearance::Hidden => WordContentControlAppearance::Hidden,
            }),
            color.map(|color| WordColor::from_validated(color.value())),
            binding.map(|binding| {
                let (store, xpath, prefix_mappings) = binding.into_parts();
                WordDataBinding::new(
                    WordCustomXmlStoreId::from_index(store.index() as u32),
                    xpath,
                    prefix_mappings,
                )
            }),
            Self::lower_content_control_kind(kind),
        )
    }

    fn lower_content_control_kind(kind: hir::ContentControlKind) -> WordContentControlKind {
        match kind {
            hir::ContentControlKind::RichText { multiline } => {
                WordContentControlKind::RichText { multiline }
            }
            hir::ContentControlKind::PlainText { multiline } => {
                WordContentControlKind::PlainText { multiline }
            }
            hir::ContentControlKind::ComboBox { items, last_value } => {
                WordContentControlKind::ComboBox {
                    items: items.into_iter().map(Self::lower_choice_item).collect(),
                    last_value,
                }
            }
            hir::ContentControlKind::DropDownList { items, last_value } => {
                WordContentControlKind::DropDownList {
                    items: items.into_iter().map(Self::lower_choice_item).collect(),
                    last_value,
                }
            }
            hir::ContentControlKind::Date {
                full_date,
                date_format,
                language,
            } => WordContentControlKind::Date {
                full_date,
                date_format,
                language,
            },
            hir::ContentControlKind::Picture => WordContentControlKind::Picture,
            hir::ContentControlKind::Group => WordContentControlKind::Group,
            hir::ContentControlKind::Equation => WordContentControlKind::Equation,
            hir::ContentControlKind::Citation => WordContentControlKind::Citation,
            hir::ContentControlKind::Bibliography => WordContentControlKind::Bibliography,
            hir::ContentControlKind::RepeatingSectionItem => {
                WordContentControlKind::RepeatingSectionItem
            }
            hir::ContentControlKind::Checkbox {
                checked,
                checked_symbol,
                checked_font,
                unchecked_symbol,
                unchecked_font,
            } => WordContentControlKind::Checkbox {
                checked,
                checked_symbol,
                checked_font,
                unchecked_symbol,
                unchecked_font,
            },
            hir::ContentControlKind::BuildingBlock {
                gallery,
                category,
                section_title,
                allow_insert_delete,
            } => WordContentControlKind::BuildingBlock {
                gallery,
                category,
                section_title,
                allow_insert_delete,
            },
            hir::ContentControlKind::RepeatingSection {
                section_title,
                allow_insert_delete,
            } => WordContentControlKind::RepeatingSection {
                section_title,
                allow_insert_delete,
            },
        }
    }

    fn lower_choice_item(item: hir::ChoiceItem) -> WordChoiceItem {
        let (display, value) = item.into_parts();
        WordChoiceItem::new(display, value)
    }

    pub(super) fn resolve_image_extent(
        size: hir::ImageSizeSpec,
        pixels: PixelDimensions,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<EmuSize> {
        const MAX_POSITIVE_COORDINATE: u128 = 27_273_042_316_900;
        match size {
            hir::ImageSizeSpec::Exact { width, height } => Some(EmuSize::new(
                Self::lower_emu(width),
                Self::lower_emu(height),
            )),
            hir::ImageSizeSpec::FitWidth(width) => {
                let width_emu = Self::lower_emu(width);
                let computed = Self::round_scaled(
                    width_emu.value() as u128,
                    1,
                    u128::from(pixels.height()),
                    u128::from(pixels.width()),
                )
                .filter(|value| *value > 0 && *value <= MAX_POSITIVE_COORDINATE)
                .and_then(|value| i64::try_from(value).ok());
                match computed {
                    Some(height_emu) => {
                        Some(EmuSize::new(width_emu, Emu::from_rounded(height_emu)))
                    }
                    None => {
                        diagnostics.push(Diagnostic::invalid_image_size(
                            "height",
                            "computed proportional height out of range",
                            origin,
                        ));
                        None
                    }
                }
            }
            hir::ImageSizeSpec::FitHeight(height) => {
                let height_emu = Self::lower_emu(height);
                let computed = Self::round_scaled(
                    height_emu.value() as u128,
                    1,
                    u128::from(pixels.width()),
                    u128::from(pixels.height()),
                )
                .filter(|value| *value > 0 && *value <= MAX_POSITIVE_COORDINATE)
                .and_then(|value| i64::try_from(value).ok());
                match computed {
                    Some(width_emu) => Some(EmuSize::new(Emu::from_rounded(width_emu), height_emu)),
                    None => {
                        diagnostics.push(Diagnostic::invalid_image_size(
                            "width",
                            "computed proportional width out of range",
                            origin,
                        ));
                        None
                    }
                }
            }
        }
    }

    fn lower_emu(length: hir::Length) -> Emu {
        let (numerator, denominator, unit) = length.into_parts();
        let factor = match unit {
            hir::LengthUnit::Points => 12_700_u128,
            hir::LengthUnit::Millimeters => 36_000,
            hir::LengthUnit::Centimeters => 360_000,
            hir::LengthUnit::Inches => 914_400,
        };
        let rounded = Self::round_scaled(numerator, denominator, factor, 1)
            .and_then(|value| i64::try_from(value).ok())
            .expect("Surface validation guarantees representable image dimensions");
        Emu::from_rounded(rounded)
    }
    fn lower_twips(length: hir::Length) -> Twips {
        let (numerator, denominator, unit) = length.into_parts();
        Twips::from_rounded(
            Self::length_to_twips(numerator, denominator, unit)
                .expect("Surface validation guarantees representable absolute lengths"),
        )
    }
    fn lower_nonnegative_twips(length: hir::Length) -> Twips {
        let (numerator, denominator, unit) = length.into_parts();
        Twips::from_rounded(
            Self::length_to_nonnegative_twips(numerator, denominator, unit)
                .expect("Surface validation guarantees representable nonnegative lengths"),
        )
    }

    fn length_to_twips(numerator: u128, denominator: u128, unit: hir::LengthUnit) -> Option<u32> {
        Self::length_to_nonnegative_twips(numerator, denominator, unit).filter(|value| *value > 0)
    }

    fn length_to_nonnegative_twips(
        numerator: u128,
        denominator: u128,
        unit: hir::LengthUnit,
    ) -> Option<u32> {
        let (factor_numerator, factor_denominator) = match unit {
            hir::LengthUnit::Points => (20_u128, 1_u128),
            hir::LengthUnit::Millimeters => (7_200, 127),
            hir::LengthUnit::Centimeters => (72_000, 127),
            hir::LengthUnit::Inches => (1_440, 1),
        };
        let rounded =
            Self::round_scaled(numerator, denominator, factor_numerator, factor_denominator)?;
        u32::try_from(rounded).ok()
    }

    fn round_scaled(
        numerator: u128,
        denominator: u128,
        factor_numerator: u128,
        factor_denominator: u128,
    ) -> Option<u128> {
        let scaled_numerator = numerator.checked_mul(factor_numerator)?;
        let scaled_denominator = denominator.checked_mul(factor_denominator)?;
        let whole = scaled_numerator / scaled_denominator;
        let remainder = scaled_numerator % scaled_denominator;
        whole.checked_add((remainder >= scaled_denominator / 2 + scaled_denominator % 2) as u128)
    }
}
