use indexmap::IndexMap;

use crate::core;
use crate::diagnostic::Diagnostic;
use crate::source::ParagraphSyntaxOrigin;

use super::{
    AssetCatalog, BaselineOffset, BaselinePosition, Block, BlockBreakKind, BlockContentControl,
    Bookmark, BookmarkSymbol, BorderSize, BorderSpace, BorderStyle, BreakClear,
    BuiltinParagraphStyleOverride, CharSpacing, CharacterIndent, CharacterStyle, CharacterStyleId,
    CharacterStyleProperties, ChoiceItem, ColorIntent, ColumnCount, ColumnLayout, Comment,
    CommentAuthor, CommentCatalog, CommentRange, ContentControlAppearance, ContentControlKind,
    ContentControlLock, ContentControlProperties, CustomXmlCatalog, CustomXmlPayload,
    CustomXmlStore, DataBinding, Document, DocumentGrid, DocumentGridType, DocumentParts,
    DocumentSettings, EmphasisMark, Figure, FitWidth, Flow, FlowArena, FontFamilyIntent,
    FontFamilyPlan, FontProperties, FontScalePercent, FontSize, HeaderFooterBinding,
    HeaderFooterKind, HeaderFooterSlot, HighlightColor, HirBookmarkId, HirCommentId,
    HirCustomXmlStoreId, HirListId, HirNoteId, HirNumberingId, HirRevisionId, Hyperlink,
    HyphenationMode, ImageAlignment, ImageSizeSpec, Inline, InlineBreakKind, InlineContentControl,
    InlineFieldIntent, InlineFieldKind, InlineFigure, InlineMath, InlineSequence, InlineSymbol,
    Kerning, LanguageTag, Length, LengthUnit, LineNumberCountBy, LineNumberRestart,
    LineNumberStart, LineNumbering, LineSpacing, LineUnitSpacing, LinkTarget, ListBlock,
    ListConfig, ListEntry, ListItem, ListKind, ListStart, MathBlock, MathNumber, MathSettings,
    Metadata, Note, NoteCatalog, NoteKind, NoteReference, NumberingAlignment, NumberingCatalog,
    NumberingDefinition, NumberingFormat, NumberingLevelParts, NumberingLevelSpec,
    NumberingRestart, NumberingSuffix, OutlineLevel, PageIntent, PageMargins, PageNumberFormat,
    PageNumberStart, PageNumbering, PageOrientation, PageSetup, PageSize, PageSizePreset,
    Paragraph, ParagraphAlignment, ParagraphBorder, ParagraphBorders, ParagraphColor,
    ParagraphDirection, ParagraphFormat, ParagraphIndentation, ParagraphLineNumbering,
    ParagraphOutlineLevel, ParagraphPagination, ParagraphRole, ParagraphShading, ParagraphSpacing,
    ParagraphStyle, ParagraphStyleBase, ParagraphStyleId, ParagraphStyleProperties,
    ParagraphTextDirection, ParagraphTypography, PunctuationCompression, ReferenceMode, Region,
    RegionCatalog, Revision, RevisionCatalog, RevisionKind, RevisionRange, RgbColor, Section,
    SectionBreakType, SectionFormat, SeqNumberFormat, ShadingPattern, SignedLength, StyleCatalog,
    StyleRefTarget, SymbolCatalog, TabAlignment, TabLeader, TabStop, Table, TableAlignment,
    TableBorders, TableCell, TableCellBorders, TableCellFormat, TableCellMargins,
    TableCellVerticalAlignment, TableDirection, TableFormat, TableLayout, TableOfContentsIntent,
    TableRow, TableRowFormat, TableRowHeight, TableWidth, TextAlignment, TextFragment, Textbox,
    TextboxBorder, TextboxFill, TextboxHorizontalRelativeTo, TextboxMargins, TextboxTextDirection,
    TextboxVerticalAlignment, TextboxVerticalRelativeTo, TextboxWrap, Theme, TocLevelRange,
    TocTarget, UnderlineColor, UnderlineStyle,
};

#[derive(Clone, Copy)]
struct ListScopeEntry {
    id: HirListId,
    active_numbering: Option<HirNumberingId>,
    is_unordered: bool,
}

#[derive(Default)]
struct ListScope {
    next_id: u32,
    entries: IndexMap<String, ListScopeEntry>,
}

impl ListScope {
    fn register(
        &mut self,
        name: String,
        active_numbering: Option<HirNumberingId>,
        is_unordered: bool,
        origin: crate::source::SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<HirListId> {
        if self.entries.contains_key(&name) {
            diagnostics.push(Diagnostic::duplicate_list_id(&name, origin));
            return None;
        }
        let id = HirListId::from_index(self.next_id);
        self.next_id += 1;
        self.entries.insert(
            name,
            ListScopeEntry {
                id,
                active_numbering,
                is_unordered,
            },
        );
        Some(id)
    }

    fn lookup(&self, name: &str) -> Option<ListScopeEntry> {
        self.entries.get(name).copied()
    }
}

#[derive(Clone, Copy)]
struct ActiveListContext {
    depth: usize,
    active_numbering: Option<HirNumberingId>,
    is_unordered: bool,
}

pub(crate) struct CoreLower {
    document: core::Document,
}

impl CoreLower {
    pub(crate) const fn new(document: core::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Result<Document, Vec<Diagnostic>> {
        let core::DocumentParts {
            sections: source_sections,
            metadata,
            settings,
            theme,
            styles,
            numberings,
            notes: source_notes,
            bookmarks: source_bookmarks,
            comments: source_comments,
            revisions: source_revisions,
            custom_xml: source_custom_xml,
            origin,
            syntax,
        } = self.document.into_parts();
        let metadata = metadata.map(Self::lower_metadata);
        let settings = settings.map(Self::lower_settings);
        let theme = theme.map(Self::lower_theme);
        let styles = Self::lower_styles(styles);
        let numberings = Self::lower_numberings(numberings);
        let symbols = SymbolCatalog::new(
            source_bookmarks
                .into_symbols()
                .into_iter()
                .map(|(name, origin)| BookmarkSymbol::new(name, origin))
                .collect(),
        );
        let mut diagnostics = Vec::new();
        let mut assets = AssetCatalog::new();
        let mut flows = FlowArena::new();
        let mut regions = RegionCatalog::new();
        let mut notes = NoteCatalog::new();
        let mut custom_xml = CustomXmlCatalog::new();
        for (index, source_store) in source_custom_xml.into_stores().into_iter().enumerate() {
            let (item_id, xml, schemas, store_origin) = source_store.into_parts();
            let id = custom_xml.register(CustomXmlStore::new(
                item_id,
                CustomXmlPayload::new(xml),
                schemas,
                store_origin,
            ));
            debug_assert_eq!(id, HirCustomXmlStoreId::from_index(index as u32));
        }
        for (index, source_note) in source_notes.into_notes().into_iter().enumerate() {
            let (kind, blocks, note_origin) = source_note.into_parts();
            let kind = match kind {
                core::NoteKind::Footnote => NoteKind::Footnote,
                core::NoteKind::Endnote => NoteKind::Endnote,
            };
            let mut note_lists = ListScope::default();
            let blocks = Self::lower_blocks(
                blocks,
                &mut assets,
                &symbols,
                &numberings,
                &mut note_lists,
                None,
                &mut flows,
                &mut diagnostics,
            );
            let content = flows.register(Flow::new(blocks, note_origin));
            let id = notes.register(Note::new(kind, content, note_origin));
            debug_assert_eq!(id, HirNoteId::from_index(index));
        }
        let mut comments = CommentCatalog::new();
        for (index, source_comment) in source_comments.into_comments().into_iter().enumerate() {
            let (author, blocks, comment_origin) = source_comment.into_parts();
            let (name, initials) = author.into_parts();
            let mut comment_lists = ListScope::default();
            let blocks = Self::lower_blocks(
                blocks,
                &mut assets,
                &symbols,
                &numberings,
                &mut comment_lists,
                None,
                &mut flows,
                &mut diagnostics,
            );
            let content = flows.register(Flow::new(blocks, comment_origin));
            let id = comments.register(Comment::new(
                CommentAuthor::new(
                    Self::lower_text_fragment(name),
                    initials.map(Self::lower_text_fragment),
                ),
                content,
                comment_origin,
            ));
            debug_assert_eq!(id, HirCommentId::from_index(index));
        }
        let revisions = RevisionCatalog::new(
            source_revisions
                .into_revisions()
                .into_iter()
                .map(|revision| {
                    let (kind, author, date, revision_origin) = revision.into_parts();
                    Revision::new(
                        match kind {
                            core::RevisionKind::Insert => RevisionKind::Insert,
                            core::RevisionKind::Delete => RevisionKind::Delete,
                        },
                        Self::lower_text_fragment(author),
                        date.map(Self::lower_text_fragment),
                        revision_origin,
                    )
                })
                .collect(),
        );
        let mut main_lists = ListScope::default();
        let mut sections = Vec::with_capacity(source_sections.len());
        for section in source_sections {
            let (blocks, source_regions, format, explicit, section_origin) = section.into_parts();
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
                None => PageIntent::ConsumerDefault,
                Some(page) => {
                    let core::PageSetupParts {
                        size,
                        orientation,
                        margins,
                        header_distance,
                        footer_distance,
                        gutter,
                        mirror_margins,
                    } = page.into_parts();
                    let size = match size {
                        core::PageSize::Preset(size) => PageSize::Preset(match size {
                            core::PageSizePreset::A3 => PageSizePreset::A3,
                            core::PageSizePreset::A4 => PageSizePreset::A4,
                            core::PageSizePreset::A5 => PageSizePreset::A5,
                            core::PageSizePreset::Letter => PageSizePreset::Letter,
                            core::PageSizePreset::Legal => PageSizePreset::Legal,
                            core::PageSizePreset::Tabloid => PageSizePreset::Tabloid,
                        }),
                        core::PageSize::Custom { width, height } => PageSize::Custom {
                            width: Self::lower_length(width),
                            height: Self::lower_length(height),
                        },
                    };
                    let (top, right, bottom, left) = margins.into_parts();
                    PageIntent::Explicit(PageSetup::new(
                        size,
                        orientation.map(|value| match value {
                            core::PageOrientation::Portrait => PageOrientation::Portrait,
                            core::PageOrientation::Landscape => PageOrientation::Landscape,
                        }),
                        PageMargins::new(
                            Self::lower_length(top),
                            Self::lower_length(right),
                            Self::lower_length(bottom),
                            Self::lower_length(left),
                        ),
                        Self::lower_length(header_distance),
                        Self::lower_length(footer_distance),
                        Self::lower_length(gutter),
                        mirror_margins,
                    ))
                }
            };
            let columns = columns.map(|columns| {
                let (count, spacing, separator) = columns.into_parts();
                ColumnLayout::new(
                    ColumnCount::from_validated(count.value()),
                    spacing.map(Self::lower_length),
                    separator,
                )
            });
            let line_numbering = line_numbering.map(|line_numbering| {
                let (count_by, start, restart, distance) = line_numbering.into_parts();
                LineNumbering::from_validated(
                    LineNumberCountBy::from_validated(count_by.value()),
                    LineNumberStart::from_validated(start.value()),
                    match restart {
                        core::LineNumberRestart::Continuous => LineNumberRestart::Continuous,
                        core::LineNumberRestart::Page => LineNumberRestart::Page,
                        core::LineNumberRestart::Section => LineNumberRestart::Section,
                    },
                    distance.map(Self::lower_length),
                )
            });
            let break_type = break_type.map(|break_type| match break_type {
                core::SectionBreakType::NextPage => SectionBreakType::NextPage,
                core::SectionBreakType::Continuous => SectionBreakType::Continuous,
                core::SectionBreakType::EvenPage => SectionBreakType::EvenPage,
                core::SectionBreakType::OddPage => SectionBreakType::OddPage,
            });
            let page_numbering = page_numbering.map(|page_numbering| {
                let (format, start) = page_numbering.into_parts();
                PageNumbering::from_validated(
                    format.map(|format| match format {
                        core::PageNumberFormat::Decimal => PageNumberFormat::Decimal,
                        core::PageNumberFormat::UpperRoman => PageNumberFormat::UpperRoman,
                        core::PageNumberFormat::LowerRoman => PageNumberFormat::LowerRoman,
                        core::PageNumberFormat::UpperLetter => PageNumberFormat::UpperLetter,
                        core::PageNumberFormat::LowerLetter => PageNumberFormat::LowerLetter,
                    }),
                    start.map(|start| PageNumberStart::from_validated(start.value())),
                )
            });
            let doc_grid = doc_grid.map(|doc_grid| {
                let (grid_type, line_pitch, char_space) = doc_grid.into_parts();
                DocumentGrid::from_validated(
                    grid_type.map(|grid_type| match grid_type {
                        core::DocumentGridType::Default => DocumentGridType::Default,
                        core::DocumentGridType::Lines => DocumentGridType::Lines,
                        core::DocumentGridType::LinesAndChars => DocumentGridType::LinesAndChars,
                        core::DocumentGridType::SnapToChars => DocumentGridType::SnapToChars,
                    }),
                    line_pitch.map(Self::lower_length),
                    char_space,
                )
            });
            let format = SectionFormat::new(
                page,
                columns,
                line_numbering,
                break_type,
                page_numbering,
                doc_grid,
                different_first_page,
            );
            let blocks = Self::lower_blocks(
                blocks,
                &mut assets,
                &symbols,
                &numberings,
                &mut main_lists,
                None,
                &mut flows,
                &mut diagnostics,
            );
            let content = flows.register(Flow::new(blocks, section_origin));
            let mut header_footer = HeaderFooterBinding::inherited();
            for source_region in source_regions {
                let (kind, slot, blocks, region_origin) = source_region.into_parts();
                let kind = match kind {
                    core::HeaderFooterKind::Header => HeaderFooterKind::Header,
                    core::HeaderFooterKind::Footer => HeaderFooterKind::Footer,
                };
                let slot = match slot {
                    core::HeaderFooterSlot::Default => HeaderFooterSlot::Default,
                    core::HeaderFooterSlot::First => HeaderFooterSlot::First,
                    core::HeaderFooterSlot::Even => HeaderFooterSlot::Even,
                };
                let mut region_lists = ListScope::default();
                let blocks = Self::lower_blocks(
                    blocks,
                    &mut assets,
                    &symbols,
                    &numberings,
                    &mut region_lists,
                    None,
                    &mut flows,
                    &mut diagnostics,
                );
                let flow = flows.register(Flow::new(blocks, region_origin));
                let region = regions.register(Region::new(kind, slot, flow, region_origin));
                header_footer.bind(kind, slot, region);
            }
            sections.push(Section::new(
                content,
                format,
                header_footer,
                explicit,
                section_origin,
            ));
        }
        let document = Document::new(DocumentParts {
            metadata,
            settings,
            theme,
            styles,
            numberings,
            sections,
            flows,
            regions,
            assets,
            notes,
            symbols,
            comments,
            revisions,
            custom_xml,
            origin,
            syntax,
        });
        if diagnostics.is_empty() {
            Ok(document)
        } else {
            Err(diagnostics)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_blocks(
        blocks: Vec<core::Block>,
        assets: &mut AssetCatalog,
        symbols: &SymbolCatalog,
        numberings: &NumberingCatalog,
        list_scope: &mut ListScope,
        active_list: Option<ActiveListContext>,
        flows: &mut FlowArena,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<Block> {
        let mut lowered = Vec::with_capacity(blocks.len());
        for block in blocks {
            let block = match block {
                core::Block::Paragraph(paragraph) => {
                    let (content, style, direct, origin, syntax) = paragraph.into_parts();
                    Block::Paragraph(Paragraph::new(
                        Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                        ParagraphRole::Body,
                        style.map(Self::lower_style_id),
                        Self::lower_paragraph_format(direct),
                        origin,
                        syntax,
                    ))
                }
                core::Block::Heading(heading) => {
                    let (level, content, origin, syntax) = heading.into_parts();
                    Block::Paragraph(Paragraph::new(
                        Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                        ParagraphRole::Heading(OutlineLevel::from_validated(level.value())),
                        None,
                        ParagraphFormat::default(),
                        origin,
                        ParagraphSyntaxOrigin::Heading(syntax),
                    ))
                }
                core::Block::List(list) => Block::List(Self::lower_list(
                    list,
                    assets,
                    symbols,
                    numberings,
                    list_scope,
                    active_list,
                    flows,
                    diagnostics,
                )),
                core::Block::Table(table) => {
                    let (layout, width, columns, format, header, rows, origin) = table.into_parts();
                    let header = header.map(|row| {
                        Self::lower_table_row(
                            row,
                            assets,
                            symbols,
                            numberings,
                            list_scope,
                            flows,
                            diagnostics,
                        )
                    });
                    let rows = rows
                        .into_iter()
                        .map(|row| {
                            Self::lower_table_row(
                                row,
                                assets,
                                symbols,
                                numberings,
                                list_scope,
                                flows,
                                diagnostics,
                            )
                        })
                        .collect();
                    Block::Table(Table::new(
                        layout.map(|layout| match layout {
                            core::TableLayout::Fixed => TableLayout::Fixed,
                            core::TableLayout::Autofit => TableLayout::Autofit,
                        }),
                        width.map(Self::lower_table_width),
                        columns.into_iter().map(Self::lower_table_width).collect(),
                        Self::lower_table_format(format),
                        header,
                        rows,
                        origin,
                    ))
                }
                core::Block::Image(image) => {
                    let (
                        source,
                        source_origin,
                        size,
                        alt_text,
                        alignment,
                        keep_with_next,
                        image_origin,
                    ) = image.into_parts();
                    let asset = assets.register(source, source_origin);
                    let (text, provenance, text_origin) = alt_text.into_parts();
                    let alignment = alignment.map(|alignment| match alignment {
                        core::ImageAlignment::Left => ImageAlignment::Left,
                        core::ImageAlignment::Center => ImageAlignment::Center,
                        core::ImageAlignment::Right => ImageAlignment::Right,
                    });
                    Block::Figure(Figure::new(
                        asset,
                        Self::lower_image_size(size),
                        TextFragment::new(text, provenance, text_origin),
                        alignment,
                        keep_with_next,
                        image_origin,
                    ))
                }
                core::Block::Textbox(textbox) => {
                    Self::lower_textbox(textbox, assets, symbols, numberings, flows, diagnostics)
                }
                core::Block::Math(math) => {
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
                    let number = match number {
                        core::MathNumber::None => MathNumber::None,
                        core::MathNumber::Literal(text) => {
                            MathNumber::Literal(Self::lower_text_fragment(text))
                        }
                        core::MathNumber::Sequence(inlines) => MathNumber::Sequence(
                            Self::lower_inline_sequence(inlines, assets, symbols, diagnostics),
                        ),
                        core::MathNumber::Auto(_) => {
                            unreachable!("auto math numbers are resolved before HIR lowering")
                        }
                    };
                    Block::Math(MathBlock::new(
                        expression,
                        alignment,
                        number,
                        label.map(|id| HirBookmarkId::from_index(id.index())),
                        style.map(Self::lower_style_id),
                        Self::lower_paragraph_spacing(spacing),
                        font_size.map(|s| FontSize::from_validated(s.half_points())),
                        color.map(|c| RgbColor::from_validated(c.value())),
                        math_origin,
                    ))
                }
                core::Block::ContentControl(control) => Self::lower_block_content_control(
                    control,
                    assets,
                    symbols,
                    numberings,
                    list_scope,
                    flows,
                    diagnostics,
                ),
                core::Block::TableOfContents(toc) => {
                    let (target, include_page_numbers, hyperlinks, origin) = toc.into_parts();
                    let target = match target {
                        core::TocTarget::Outline(levels) => {
                            let (start, end) = levels.into_parts();
                            TocTarget::Outline(TocLevelRange::from_validated(start, end))
                        }
                        core::TocTarget::Sequence(sequence) => TocTarget::Sequence(sequence),
                    };
                    Block::TableOfContents(TableOfContentsIntent::new(
                        target,
                        include_page_numbers,
                        hyperlinks,
                        origin,
                    ))
                }
                core::Block::Caption(_) | core::Block::Bibliography(_) => {
                    unreachable!(
                        "captions and bibliography blocks are resolved before HIR lowering"
                    )
                }
                core::Block::Break { kind, origin } => Block::Break {
                    kind: match kind {
                        core::BlockBreakKind::Page => BlockBreakKind::Page,
                        core::BlockBreakKind::Column => BlockBreakKind::Column,
                    },
                    origin,
                },
            };
            lowered.push(block);
        }
        lowered
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_list(
        list: core::ListBlock,
        assets: &mut AssetCatalog,
        symbols: &SymbolCatalog,
        numberings: &NumberingCatalog,
        list_scope: &mut ListScope,
        parent_list: Option<ActiveListContext>,
        flows: &mut FlowArena,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> ListBlock {
        let (config, id, entries, origin, syntax) = list.into_parts();
        let depth = parent_list.map_or(0, |parent| parent.depth + 1);
        let (config, child_context) = match config {
            core::ListConfig::Builtin {
                kind,
                format,
                text,
                start,
            } => {
                let kind = match kind {
                    core::ListKind::Unordered => ListKind::Unordered,
                    core::ListKind::Ordered => ListKind::Ordered,
                };
                let format = format.map(Self::lower_numbering_format);
                let is_unordered =
                    format.map_or(kind == ListKind::Unordered, NumberingFormat::is_unordered);
                (
                    ListConfig::Builtin {
                        kind,
                        format,
                        text,
                        start: ListStart::from_validated(start.value()),
                    },
                    ActiveListContext {
                        depth,
                        active_numbering: None,
                        is_unordered,
                    },
                )
            }
            core::ListConfig::Named { definition, start } => {
                let definition = HirNumberingId::from_index(definition.index());
                let is_unordered = numberings
                    .get(definition)
                    .and_then(|def| def.levels().get(depth))
                    .is_some_and(|level| level.format().is_unordered());
                (
                    ListConfig::Named {
                        definition,
                        start: start.map(|value| ListStart::from_validated(value.value())),
                    },
                    ActiveListContext {
                        depth,
                        active_numbering: Some(definition),
                        is_unordered,
                    },
                )
            }
            core::ListConfig::Inherit { start } => {
                let inherited_numbering = parent_list.and_then(|parent| parent.active_numbering);
                let mut is_unordered = parent_list.is_some_and(|parent| parent.is_unordered);
                if let Some(def_id) = inherited_numbering
                    && let Some(def) = numberings.get(def_id)
                {
                    if depth >= def.levels().len() {
                        diagnostics.push(Diagnostic::list_depth_exceeded(
                            depth + 1,
                            def.levels().len(),
                            origin,
                        ));
                    } else {
                        is_unordered = def.levels()[depth].format().is_unordered();
                        if is_unordered && let Some(start_val) = start {
                            diagnostics.push(Diagnostic::invalid_unordered_list_start(
                                &start_val.value().to_string(),
                                origin,
                            ));
                        }
                    }
                } else if is_unordered && let Some(start_val) = start {
                    diagnostics.push(Diagnostic::invalid_unordered_list_start(
                        &start_val.value().to_string(),
                        origin,
                    ));
                }
                (
                    ListConfig::Inherit {
                        start: start.map(|value| ListStart::from_validated(value.value())),
                    },
                    ActiveListContext {
                        depth,
                        active_numbering: inherited_numbering,
                        is_unordered,
                    },
                )
            }
            core::ListConfig::ContinueFrom {
                target,
                target_origin,
            } => {
                if let Some(entry) = list_scope.lookup(&target) {
                    (
                        ListConfig::ContinueFrom { target: entry.id },
                        ActiveListContext {
                            depth,
                            active_numbering: entry.active_numbering,
                            is_unordered: entry.is_unordered,
                        },
                    )
                } else {
                    diagnostics.push(Diagnostic::unknown_list_id(&target, target_origin));
                    (
                        ListConfig::Builtin {
                            kind: ListKind::Ordered,
                            format: None,
                            text: None,
                            start: ListStart::from_validated(1),
                        },
                        ActiveListContext {
                            depth,
                            active_numbering: None,
                            is_unordered: false,
                        },
                    )
                }
            }
        };

        let resolved_id = id.and_then(|(name, id_origin)| {
            list_scope.register(
                name,
                child_context.active_numbering,
                child_context.is_unordered,
                id_origin,
                diagnostics,
            )
        });

        let lowered_entries = entries
            .into_iter()
            .map(|entry| match entry {
                core::ListEntry::Item(item) => {
                    let (body, item_origin) = item.into_parts();
                    let lowered_item = match body {
                        core::ListItemBody::Inline(content) => ListItem::inline(
                            Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                            item_origin,
                        ),
                        core::ListItemBody::Blocks(blocks) => ListItem::blocks(
                            Self::lower_blocks(
                                blocks,
                                assets,
                                symbols,
                                numberings,
                                list_scope,
                                Some(child_context),
                                flows,
                                diagnostics,
                            ),
                            item_origin,
                        ),
                    };
                    ListEntry::Item(lowered_item)
                }
                core::ListEntry::SubList(sublist) => ListEntry::SubList(Self::lower_list(
                    sublist,
                    assets,
                    symbols,
                    numberings,
                    list_scope,
                    Some(child_context),
                    flows,
                    diagnostics,
                )),
            })
            .collect();

        ListBlock::new(config, resolved_id, lowered_entries, origin, syntax)
    }

    fn lower_numberings(catalog: core::NumberingCatalog) -> NumberingCatalog {
        let (definitions, heading_numbering) = catalog.into_parts();
        let definitions = definitions
            .into_iter()
            .map(|definition| {
                let (_name, _apply_to_headings, levels, _origin) = definition.into_parts();
                let levels = levels
                    .into_iter()
                    .map(|level| {
                        let core::NumberingLevelParts {
                            format,
                            text,
                            start,
                            alignment,
                            suffix,
                            indent,
                            hanging,
                            restart,
                        } = level.into_parts();
                        NumberingLevelSpec::new(NumberingLevelParts {
                            format: Self::lower_numbering_format(format),
                            text,
                            start: ListStart::from_validated(start.value()),
                            alignment: match alignment {
                                core::NumberingAlignment::Left => NumberingAlignment::Left,
                                core::NumberingAlignment::Center => NumberingAlignment::Center,
                                core::NumberingAlignment::Right => NumberingAlignment::Right,
                            },
                            suffix: suffix.map(|suffix| match suffix {
                                core::NumberingSuffix::Tab => NumberingSuffix::Tab,
                                core::NumberingSuffix::Space => NumberingSuffix::Space,
                                core::NumberingSuffix::Nothing => NumberingSuffix::Nothing,
                            }),
                            indent: indent.map(Self::lower_length),
                            hanging: hanging.map(Self::lower_length),
                            restart: restart.map(|restart| match restart {
                                core::NumberingRestart::Never => NumberingRestart::Never,
                                core::NumberingRestart::AfterLevel(level) => {
                                    NumberingRestart::AfterLevel(level)
                                }
                            }),
                        })
                    })
                    .collect();
                NumberingDefinition::new(levels)
            })
            .collect();
        NumberingCatalog::new(
            definitions,
            heading_numbering.map(|id| HirNumberingId::from_index(id.index())),
        )
    }

    const fn lower_numbering_format(format: core::NumberingFormat) -> NumberingFormat {
        match format {
            core::NumberingFormat::Bullet => NumberingFormat::Bullet,
            core::NumberingFormat::Decimal => NumberingFormat::Decimal,
            core::NumberingFormat::DecimalZero => NumberingFormat::DecimalZero,
            core::NumberingFormat::LowerRoman => NumberingFormat::LowerRoman,
            core::NumberingFormat::UpperRoman => NumberingFormat::UpperRoman,
            core::NumberingFormat::LowerLetter => NumberingFormat::LowerLetter,
            core::NumberingFormat::UpperLetter => NumberingFormat::UpperLetter,
            core::NumberingFormat::ChineseCounting => NumberingFormat::ChineseCounting,
            core::NumberingFormat::ChineseCountingThousand => {
                NumberingFormat::ChineseCountingThousand
            }
            core::NumberingFormat::ChineseLegalSimplified => {
                NumberingFormat::ChineseLegalSimplified
            }
            core::NumberingFormat::IdeographTraditional => NumberingFormat::IdeographTraditional,
            core::NumberingFormat::IdeographEnclosedCircle => {
                NumberingFormat::IdeographEnclosedCircle
            }
            core::NumberingFormat::None => NumberingFormat::None,
        }
    }

    fn lower_block_content_control(
        control: core::BlockContentControl,
        assets: &mut AssetCatalog,
        symbols: &SymbolCatalog,
        numberings: &NumberingCatalog,
        list_scope: &mut ListScope,
        flows: &mut FlowArena,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Block {
        let (properties, blocks, origin) = control.into_parts();
        let inner_blocks = Self::lower_blocks(
            blocks,
            assets,
            symbols,
            numberings,
            list_scope,
            None,
            flows,
            diagnostics,
        );
        let content = flows.register(Flow::new(inner_blocks, origin));
        Block::ContentControl(BlockContentControl::new(
            Self::lower_content_control_properties(properties),
            content,
            origin,
        ))
    }

    fn lower_textbox(
        textbox: core::Textbox,
        assets: &mut AssetCatalog,
        symbols: &SymbolCatalog,
        numberings: &NumberingCatalog,
        flows: &mut FlowArena,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Block {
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
            blocks,
            textbox_origin,
        ) = textbox.into_parts();
        let mut textbox_lists = ListScope::default();
        let inner_blocks = Self::lower_blocks(
            blocks,
            assets,
            symbols,
            numberings,
            &mut textbox_lists,
            None,
            flows,
            diagnostics,
        );
        let content = flows.register(Flow::new(inner_blocks, textbox_origin));
        let (x_negative, x_length) = x.into_parts();
        let (y_negative, y_length) = y.into_parts();
        Block::Textbox(Textbox::new(
            Self::lower_length(width),
            Self::lower_length(height),
            SignedLength::from_validated(x_negative, Self::lower_length(x_length)),
            SignedLength::from_validated(y_negative, Self::lower_length(y_length)),
            match horizontal_relative_to {
                core::TextboxHorizontalRelativeTo::Page => TextboxHorizontalRelativeTo::Page,
                core::TextboxHorizontalRelativeTo::Margin => TextboxHorizontalRelativeTo::Margin,
                core::TextboxHorizontalRelativeTo::Column => TextboxHorizontalRelativeTo::Column,
                core::TextboxHorizontalRelativeTo::Character => {
                    TextboxHorizontalRelativeTo::Character
                }
            },
            match vertical_relative_to {
                core::TextboxVerticalRelativeTo::Page => TextboxVerticalRelativeTo::Page,
                core::TextboxVerticalRelativeTo::Margin => TextboxVerticalRelativeTo::Margin,
                core::TextboxVerticalRelativeTo::Paragraph => TextboxVerticalRelativeTo::Paragraph,
                core::TextboxVerticalRelativeTo::Line => TextboxVerticalRelativeTo::Line,
            },
            match wrap {
                core::TextboxWrap::None => TextboxWrap::None,
                core::TextboxWrap::Square => TextboxWrap::Square,
                core::TextboxWrap::Tight => TextboxWrap::Tight,
                core::TextboxWrap::Through => TextboxWrap::Through,
                core::TextboxWrap::TopAndBottom => TextboxWrap::TopAndBottom,
                core::TextboxWrap::BehindText => TextboxWrap::BehindText,
                core::TextboxWrap::InFrontOfText => TextboxWrap::InFrontOfText,
            },
            margins.map(Self::lower_textbox_margins),
            Self::lower_textbox_margins(wrap_margins),
            text_direction.map(|value| match value {
                core::TextboxTextDirection::Horizontal => TextboxTextDirection::Horizontal,
                core::TextboxTextDirection::VerticalRotated => {
                    TextboxTextDirection::VerticalRotated
                }
                core::TextboxTextDirection::Vertical => TextboxTextDirection::Vertical,
                core::TextboxTextDirection::BottomToTop => TextboxTextDirection::BottomToTop,
            }),
            vertical_alignment.map(|value| match value {
                core::TextboxVerticalAlignment::Top => TextboxVerticalAlignment::Top,
                core::TextboxVerticalAlignment::Center => TextboxVerticalAlignment::Center,
                core::TextboxVerticalAlignment::Bottom => TextboxVerticalAlignment::Bottom,
            }),
            match fill {
                core::TextboxFill::None => TextboxFill::None,
                core::TextboxFill::Solid(color) => {
                    TextboxFill::Solid(RgbColor::from_validated(color.value()))
                }
            },
            match border {
                core::TextboxBorder::None => TextboxBorder::None,
                core::TextboxBorder::Solid { color, width } => TextboxBorder::Solid {
                    color: RgbColor::from_validated(color.value()),
                    width: Self::lower_length(width),
                },
            },
            z_index,
            allow_overlap,
            lock_anchor,
            lock_position,
            lock_size,
            visible,
            name,
            content,
            textbox_origin,
        ))
    }

    fn lower_textbox_margins(margins: core::TextboxMargins) -> TextboxMargins {
        let (top, right, bottom, left) = margins.into_parts();
        TextboxMargins::from_validated(
            Self::lower_length(top),
            Self::lower_length(right),
            Self::lower_length(bottom),
            Self::lower_length(left),
        )
    }

    fn lower_theme(theme: core::Theme) -> Theme {
        let (major, minor, primary, text, origin) = theme.into_parts();
        Theme::new(
            Self::lower_text_fragment(major),
            Self::lower_text_fragment(minor),
            RgbColor::from_validated(primary.value()),
            RgbColor::from_validated(text.value()),
            origin,
        )
    }

    fn lower_styles(styles: core::StyleCatalog) -> StyleCatalog {
        let (source_normal, source_headings, source_tocs, source_paragraphs, source_characters) =
            styles.into_parts();
        let normal = source_normal.map(|style| {
            let (properties, origin) = style.into_parts();
            BuiltinParagraphStyleOverride::new(Self::lower_style_properties(properties), origin)
        });
        let headings = source_headings.map(|entry| {
            entry.map(|style| {
                let (properties, origin) = style.into_parts();
                BuiltinParagraphStyleOverride::new(Self::lower_style_properties(properties), origin)
            })
        });
        let tocs = source_tocs.map(|entry| {
            entry.map(|style| {
                let (properties, origin) = style.into_parts();
                BuiltinParagraphStyleOverride::new(Self::lower_style_properties(properties), origin)
            })
        });
        let (paragraph_styles, character_styles) = (
            source_paragraphs
                .into_iter()
                .map(|style| {
                    let (name, based_on, properties, origin) = style.into_parts();
                    let based_on = match based_on {
                        core::ParagraphStyleBase::Normal => ParagraphStyleBase::Normal,
                    };
                    ParagraphStyle::new(
                        name,
                        based_on,
                        Self::lower_style_properties(properties),
                        origin,
                    )
                })
                .collect::<Vec<_>>(),
            source_characters
                .into_iter()
                .map(|style| {
                    let (name, properties, origin) = style.into_parts();
                    CharacterStyle::new(
                        name,
                        Self::lower_character_style_properties(properties),
                        origin,
                    )
                })
                .collect(),
        );
        StyleCatalog::new(normal, headings, tocs, paragraph_styles, character_styles)
    }

    fn lower_character_style_properties(
        properties: core::CharacterStyleProperties,
    ) -> CharacterStyleProperties {
        let (font, color) = properties.into_parts();
        CharacterStyleProperties::new(
            Self::lower_style_font(font),
            color.map(|color| match color {
                core::ColorIntent::Rgb(value) => {
                    ColorIntent::Rgb(RgbColor::from_validated(value.value()))
                }
                core::ColorIntent::ThemePrimary => ColorIntent::ThemePrimary,
            }),
        )
    }

    fn lower_style_font(font: core::FontProperties) -> FontProperties {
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
            FontFamilyPlan::new((
                ascii.map(|intent| match intent {
                    core::FontFamilyIntent::Literal(value) => {
                        FontFamilyIntent::Literal(Self::lower_text_fragment(value))
                    }
                    core::FontFamilyIntent::ThemeMajor => FontFamilyIntent::ThemeMajor,
                    core::FontFamilyIntent::ThemeMinor => FontFamilyIntent::ThemeMinor,
                }),
                high_ansi.map(|intent| match intent {
                    core::FontFamilyIntent::Literal(value) => {
                        FontFamilyIntent::Literal(Self::lower_text_fragment(value))
                    }
                    core::FontFamilyIntent::ThemeMajor => FontFamilyIntent::ThemeMajor,
                    core::FontFamilyIntent::ThemeMinor => FontFamilyIntent::ThemeMinor,
                }),
                east_asia.map(|intent| match intent {
                    core::FontFamilyIntent::Literal(value) => {
                        FontFamilyIntent::Literal(Self::lower_text_fragment(value))
                    }
                    core::FontFamilyIntent::ThemeMajor => FontFamilyIntent::ThemeMajor,
                    core::FontFamilyIntent::ThemeMinor => FontFamilyIntent::ThemeMinor,
                }),
                complex_script.map(|intent| match intent {
                    core::FontFamilyIntent::Literal(value) => {
                        FontFamilyIntent::Literal(Self::lower_text_fragment(value))
                    }
                    core::FontFamilyIntent::ThemeMajor => FontFamilyIntent::ThemeMajor,
                    core::FontFamilyIntent::ThemeMinor => FontFamilyIntent::ThemeMinor,
                }),
            ))
        });
        let underline = underline.map(|value| match value {
            core::UnderlineStyle::None => UnderlineStyle::None,
            core::UnderlineStyle::Single => UnderlineStyle::Single,
            core::UnderlineStyle::Words => UnderlineStyle::Words,
            core::UnderlineStyle::Double => UnderlineStyle::Double,
            core::UnderlineStyle::Thick => UnderlineStyle::Thick,
            core::UnderlineStyle::Dotted => UnderlineStyle::Dotted,
            core::UnderlineStyle::DottedHeavy => UnderlineStyle::DottedHeavy,
            core::UnderlineStyle::Dash => UnderlineStyle::Dash,
            core::UnderlineStyle::DashedHeavy => UnderlineStyle::DashedHeavy,
            core::UnderlineStyle::DashLong => UnderlineStyle::DashLong,
            core::UnderlineStyle::DashLongHeavy => UnderlineStyle::DashLongHeavy,
            core::UnderlineStyle::DotDash => UnderlineStyle::DotDash,
            core::UnderlineStyle::DashDotHeavy => UnderlineStyle::DashDotHeavy,
            core::UnderlineStyle::DotDotDash => UnderlineStyle::DotDotDash,
            core::UnderlineStyle::DashDotDotHeavy => UnderlineStyle::DashDotDotHeavy,
            core::UnderlineStyle::Wave => UnderlineStyle::Wave,
            core::UnderlineStyle::WavyHeavy => UnderlineStyle::WavyHeavy,
            core::UnderlineStyle::WavyDouble => UnderlineStyle::WavyDouble,
        });
        let baseline = baseline.map(|value| match value {
            core::BaselinePosition::Normal => BaselinePosition::Normal,
            core::BaselinePosition::Superscript => BaselinePosition::Superscript,
            core::BaselinePosition::Subscript => BaselinePosition::Subscript,
        });
        let emphasis_mark = emphasis_mark.map(|value| match value {
            core::EmphasisMark::None => EmphasisMark::None,
            core::EmphasisMark::Dot => EmphasisMark::Dot,
            core::EmphasisMark::Comma => EmphasisMark::Comma,
            core::EmphasisMark::Circle => EmphasisMark::Circle,
            core::EmphasisMark::UnderDot => EmphasisMark::UnderDot,
        });
        let underline_color = underline_color.map(|value| match value {
            core::UnderlineColor::Auto => UnderlineColor::Auto,
            core::UnderlineColor::Rgb(value) => {
                UnderlineColor::Rgb(RgbColor::from_validated(value.value()))
            }
        });
        let highlight = highlight.map(|value| match value {
            core::HighlightColor::None => HighlightColor::None,
            core::HighlightColor::Black => HighlightColor::Black,
            core::HighlightColor::Blue => HighlightColor::Blue,
            core::HighlightColor::Cyan => HighlightColor::Cyan,
            core::HighlightColor::Green => HighlightColor::Green,
            core::HighlightColor::Magenta => HighlightColor::Magenta,
            core::HighlightColor::Red => HighlightColor::Red,
            core::HighlightColor::Yellow => HighlightColor::Yellow,
            core::HighlightColor::White => HighlightColor::White,
            core::HighlightColor::DarkBlue => HighlightColor::DarkBlue,
            core::HighlightColor::DarkCyan => HighlightColor::DarkCyan,
            core::HighlightColor::DarkGreen => HighlightColor::DarkGreen,
            core::HighlightColor::DarkMagenta => HighlightColor::DarkMagenta,
            core::HighlightColor::DarkRed => HighlightColor::DarkRed,
            core::HighlightColor::DarkYellow => HighlightColor::DarkYellow,
            core::HighlightColor::DarkGray => HighlightColor::DarkGray,
            core::HighlightColor::LightGray => HighlightColor::LightGray,
        });
        FontProperties::new((
            family,
            size.map(|value| FontSize::from_validated(value.half_points())),
            bold,
            italic,
            underline,
            baseline,
            strikethrough,
            emphasis_mark,
            scale.map(|value| FontScalePercent::from_validated(value.percent())),
            spacing.map(|value| CharSpacing::from_validated(value.twips())),
            position.map(|value| BaselineOffset::from_validated(value.half_points())),
            double_strikethrough,
            all_caps,
            small_caps,
            outline,
            shadow,
            emboss,
            imprint,
            hidden,
            kerning.map(|value| Kerning::from_validated(value.half_points())),
            underline_color,
            highlight,
            fit_width.map(|value| FitWidth::from_validated(value.twips())),
        ))
    }

    fn lower_style_properties(
        properties: core::ParagraphStyleProperties,
    ) -> ParagraphStyleProperties {
        let (font, color, paragraph) = properties.into_parts();
        ParagraphStyleProperties::new(
            Self::lower_style_font(font),
            color.map(|color| match color {
                core::ColorIntent::Rgb(value) => {
                    ColorIntent::Rgb(RgbColor::from_validated(value.value()))
                }
                core::ColorIntent::ThemePrimary => ColorIntent::ThemePrimary,
            }),
            Self::lower_paragraph_format(paragraph),
        )
    }

    fn lower_paragraph_format(format: core::ParagraphFormat) -> ParagraphFormat {
        let (
            alignment,
            direction,
            text_direction,
            outline_level,
            indentation,
            spacing,
            pagination,
            typography,
            borders,
            shading,
            tabs,
        ) = format.into_parts();
        let (keep_with_next, keep_together, widow_control, page_break_before) =
            pagination.into_parts();
        let (
            start,
            start_chars,
            end,
            end_chars,
            first_line,
            first_line_chars,
            hanging,
            hanging_chars,
        ) = indentation.into_parts();
        let lower_signed_length = |value: core::SignedLength| {
            let (negative, length) = value.into_parts();
            SignedLength::from_validated(negative, Self::lower_length(length))
        };
        let indentation = ParagraphIndentation::from_validated(
            start.map(lower_signed_length),
            start_chars.map(|value| CharacterIndent::from_validated(value.value())),
            end.map(lower_signed_length),
            end_chars.map(|value| CharacterIndent::from_validated(value.value())),
            first_line.map(Self::lower_length),
            first_line_chars.map(|value| CharacterIndent::from_validated(value.value())),
            hanging.map(Self::lower_length),
            hanging_chars.map(|value| CharacterIndent::from_validated(value.value())),
        );
        let spacing = Self::lower_paragraph_spacing(spacing);
        let (
            snap_to_grid,
            line_numbering,
            hyphenation,
            auto_space_latin_asian,
            auto_space_asian_numbers,
            kinsoku,
            overflow_punctuation,
            top_line_punctuation,
            word_wrap,
            adjust_right_indent,
            contextual_spacing,
            text_alignment,
        ) = typography.into_parts();
        let typography = ParagraphTypography::new((
            snap_to_grid,
            line_numbering.map(|value| match value {
                core::ParagraphLineNumbering::Include => ParagraphLineNumbering::Include,
                core::ParagraphLineNumbering::Suppress => ParagraphLineNumbering::Suppress,
            }),
            hyphenation.map(|value| match value {
                core::HyphenationMode::Auto => HyphenationMode::Auto,
                core::HyphenationMode::None => HyphenationMode::None,
            }),
            auto_space_latin_asian,
            auto_space_asian_numbers,
            kinsoku,
            overflow_punctuation,
            top_line_punctuation,
            word_wrap,
            adjust_right_indent,
            contextual_spacing,
            text_alignment.map(|value| match value {
                core::TextAlignment::Auto => TextAlignment::Auto,
                core::TextAlignment::Top => TextAlignment::Top,
                core::TextAlignment::Center => TextAlignment::Center,
                core::TextAlignment::Baseline => TextAlignment::Baseline,
                core::TextAlignment::Bottom => TextAlignment::Bottom,
            }),
        ));
        let borders = Self::lower_paragraph_borders(borders);
        let shading = shading.map(Self::lower_paragraph_shading);
        let tabs = tabs
            .into_iter()
            .map(|tab| {
                let (position, alignment, leader) = tab.into_parts();
                let alignment = match alignment {
                    core::TabAlignment::Start => TabAlignment::Start,
                    core::TabAlignment::Center => TabAlignment::Center,
                    core::TabAlignment::End => TabAlignment::End,
                    core::TabAlignment::Decimal => TabAlignment::Decimal,
                    core::TabAlignment::Bar => TabAlignment::Bar,
                    core::TabAlignment::Clear => TabAlignment::Clear,
                };
                let leader = match leader {
                    core::TabLeader::None => TabLeader::None,
                    core::TabLeader::Dot => TabLeader::Dot,
                    core::TabLeader::Hyphen => TabLeader::Hyphen,
                    core::TabLeader::Underscore => TabLeader::Underscore,
                    core::TabLeader::Heavy => TabLeader::Heavy,
                    core::TabLeader::MiddleDot => TabLeader::MiddleDot,
                };
                TabStop::from_validated(Self::lower_length(position), alignment, leader)
            })
            .collect();
        ParagraphFormat::new(
            alignment.map(Self::lower_paragraph_alignment),
            direction.map(|value| match value {
                core::ParagraphDirection::Ltr => ParagraphDirection::Ltr,
                core::ParagraphDirection::Rtl => ParagraphDirection::Rtl,
            }),
            text_direction.map(|value| match value {
                core::ParagraphTextDirection::Horizontal => ParagraphTextDirection::Horizontal,
                core::ParagraphTextDirection::Vertical => ParagraphTextDirection::Vertical,
                core::ParagraphTextDirection::BottomToTop => ParagraphTextDirection::BottomToTop,
                core::ParagraphTextDirection::HorizontalRotated => {
                    ParagraphTextDirection::HorizontalRotated
                }
                core::ParagraphTextDirection::VerticalRotated => {
                    ParagraphTextDirection::VerticalRotated
                }
                core::ParagraphTextDirection::VerticalLeftToRightRotated => {
                    ParagraphTextDirection::VerticalLeftToRightRotated
                }
            }),
            outline_level.map(Self::lower_paragraph_outline_level),
            indentation,
            spacing,
            ParagraphPagination::from_validated(
                keep_with_next,
                keep_together,
                widow_control,
                page_break_before,
            ),
            typography,
            borders,
            shading,
            tabs,
        )
    }

    fn lower_paragraph_borders(borders: core::ParagraphBorders) -> ParagraphBorders {
        let (top, left, bottom, right, between, bar) = borders.into_parts();
        ParagraphBorders::new(
            top.map(Self::lower_paragraph_border),
            left.map(Self::lower_paragraph_border),
            bottom.map(Self::lower_paragraph_border),
            right.map(Self::lower_paragraph_border),
            between.map(Self::lower_paragraph_border),
            bar.map(Self::lower_paragraph_border),
        )
    }

    fn lower_paragraph_border(border: core::ParagraphBorder) -> ParagraphBorder {
        let (style, size, space, color) = border.into_parts();
        ParagraphBorder::from_validated(
            match style {
                core::BorderStyle::None => BorderStyle::None,
                core::BorderStyle::Single => BorderStyle::Single,
                core::BorderStyle::Thick => BorderStyle::Thick,
                core::BorderStyle::Double => BorderStyle::Double,
                core::BorderStyle::Dotted => BorderStyle::Dotted,
                core::BorderStyle::Dashed => BorderStyle::Dashed,
                core::BorderStyle::DotDash => BorderStyle::DotDash,
                core::BorderStyle::DotDotDash => BorderStyle::DotDotDash,
                core::BorderStyle::Triple => BorderStyle::Triple,
                core::BorderStyle::ThinThickSmallGap => BorderStyle::ThinThickSmallGap,
                core::BorderStyle::ThickThinSmallGap => BorderStyle::ThickThinSmallGap,
                core::BorderStyle::ThinThickThinSmallGap => BorderStyle::ThinThickThinSmallGap,
                core::BorderStyle::ThinThickMediumGap => BorderStyle::ThinThickMediumGap,
                core::BorderStyle::ThickThinMediumGap => BorderStyle::ThickThinMediumGap,
                core::BorderStyle::ThinThickThinMediumGap => BorderStyle::ThinThickThinMediumGap,
                core::BorderStyle::ThinThickLargeGap => BorderStyle::ThinThickLargeGap,
                core::BorderStyle::ThickThinLargeGap => BorderStyle::ThickThinLargeGap,
                core::BorderStyle::ThinThickThinLargeGap => BorderStyle::ThinThickThinLargeGap,
                core::BorderStyle::Wave => BorderStyle::Wave,
                core::BorderStyle::DoubleWave => BorderStyle::DoubleWave,
                core::BorderStyle::DashSmallGap => BorderStyle::DashSmallGap,
                core::BorderStyle::DashDotStroked => BorderStyle::DashDotStroked,
                core::BorderStyle::ThreeDEmboss => BorderStyle::ThreeDEmboss,
                core::BorderStyle::ThreeDEngrave => BorderStyle::ThreeDEngrave,
                core::BorderStyle::Outset => BorderStyle::Outset,
                core::BorderStyle::Inset => BorderStyle::Inset,
            },
            size.map(|value| BorderSize::from_validated(value.value())),
            space.map(|value| BorderSpace::from_validated(value.value())),
            color.map(Self::lower_paragraph_color),
        )
    }

    fn lower_paragraph_color(color: core::ParagraphColor) -> ParagraphColor {
        match color {
            core::ParagraphColor::Rgb(value) => {
                ParagraphColor::Rgb(RgbColor::from_validated(value.value()))
            }
            core::ParagraphColor::Auto => ParagraphColor::Auto,
        }
    }

    fn lower_paragraph_shading(shading: core::ParagraphShading) -> ParagraphShading {
        let (fill, color, pattern) = shading.into_parts();
        ParagraphShading::new(
            fill.map(Self::lower_paragraph_color),
            color.map(Self::lower_paragraph_color),
            match pattern {
                core::ShadingPattern::Clear => ShadingPattern::Clear,
                core::ShadingPattern::Solid => ShadingPattern::Solid,
                core::ShadingPattern::Percent5 => ShadingPattern::Percent5,
                core::ShadingPattern::Percent10 => ShadingPattern::Percent10,
                core::ShadingPattern::Percent20 => ShadingPattern::Percent20,
                core::ShadingPattern::Percent25 => ShadingPattern::Percent25,
                core::ShadingPattern::Percent50 => ShadingPattern::Percent50,
                core::ShadingPattern::Percent75 => ShadingPattern::Percent75,
            },
        )
    }

    fn lower_paragraph_outline_level(level: core::ParagraphOutlineLevel) -> ParagraphOutlineLevel {
        match level {
            core::ParagraphOutlineLevel::Body => ParagraphOutlineLevel::Body,
            core::ParagraphOutlineLevel::Level(value) => ParagraphOutlineLevel::Level(value),
        }
    }

    fn lower_paragraph_alignment(alignment: core::ParagraphAlignment) -> ParagraphAlignment {
        match alignment {
            core::ParagraphAlignment::Left => ParagraphAlignment::Left,
            core::ParagraphAlignment::Center => ParagraphAlignment::Center,
            core::ParagraphAlignment::Right => ParagraphAlignment::Right,
            core::ParagraphAlignment::Justified => ParagraphAlignment::Justified,
            core::ParagraphAlignment::Distributed => ParagraphAlignment::Distributed,
        }
    }

    fn lower_style_id(id: core::ParagraphStyleId) -> ParagraphStyleId {
        ParagraphStyleId::from_validated(id.index() as u32)
    }

    fn lower_metadata(metadata: core::Metadata) -> Metadata {
        let (title, authors, language, origin) = metadata.into_parts();
        let title = title.map(Self::lower_text_fragment);
        let authors = authors.into_iter().map(Self::lower_text_fragment).collect();
        let language = language.map(|language| {
            let (text, provenance, origin) = language.into_value().into_parts();
            LanguageTag::from_validated(text, provenance, origin)
        });
        Metadata::new(title, authors, language, origin)
    }

    fn lower_paragraph_spacing(spacing: core::ParagraphSpacing) -> ParagraphSpacing {
        let (before, before_lines, after, after_lines, line) = spacing.into_parts();
        let line = line.map(|line| match line {
            core::LineSpacing::Multiple {
                numerator,
                denominator,
            } => LineSpacing::Multiple {
                numerator,
                denominator,
            },
            core::LineSpacing::Exact(length) => LineSpacing::Exact(Self::lower_length(length)),
            core::LineSpacing::AtLeast(length) => LineSpacing::AtLeast(Self::lower_length(length)),
        });
        ParagraphSpacing::from_validated(
            before.map(Self::lower_length),
            before_lines.map(|value| LineUnitSpacing::from_validated(value.value())),
            after.map(Self::lower_length),
            after_lines.map(|value| LineUnitSpacing::from_validated(value.value())),
            line,
        )
    }

    fn lower_settings(settings: core::DocumentSettings) -> DocumentSettings {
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
            core::PunctuationCompression::None => PunctuationCompression::None,
            core::PunctuationCompression::Compress => PunctuationCompression::Compress,
            core::PunctuationCompression::CompressAndKana => {
                PunctuationCompression::CompressAndKana
            }
        });
        let default_tab_stop = default_tab_stop.map(Self::lower_length);
        let lower_language = |language: core::LanguageTag| {
            let (text, provenance, tag_origin) = language.into_value().into_parts();
            LanguageTag::from_validated(text, provenance, tag_origin)
        };
        let math = math.map(|m| MathSettings {
            font: m.font.map(Self::lower_text_fragment),
            break_binary: m.break_binary,
            break_binary_sub: m.break_binary_sub,
            small_frac: m.small_frac,
            display_defaults: m.display_defaults,
            left_margin: m.left_margin.map(Self::lower_length),
            right_margin: m.right_margin.map(Self::lower_length),
            default_alignment: m.default_alignment,
            wrap_indent: m.wrap_indent.map(Self::lower_length),
            integral_limits: m.integral_limits,
            nary_limits: m.nary_limits,
        });
        DocumentSettings::new(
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

    fn lower_text_fragment(fragment: core::TextFragment) -> TextFragment {
        let (text, provenance, origin) = fragment.into_parts();
        TextFragment::new(text, provenance, origin)
    }

    fn lower_length(length: core::Length) -> Length {
        let (numerator, denominator, unit) = length.into_parts();
        let unit = match unit {
            core::LengthUnit::Points => LengthUnit::Points,
            core::LengthUnit::Millimeters => LengthUnit::Millimeters,
            core::LengthUnit::Centimeters => LengthUnit::Centimeters,
            core::LengthUnit::Inches => LengthUnit::Inches,
        };
        Length::from_validated(numerator, denominator, unit)
    }

    fn lower_table_width(width: core::TableWidth) -> TableWidth {
        match width {
            core::TableWidth::Auto => TableWidth::Auto,
            core::TableWidth::Absolute(length) => TableWidth::Absolute(Self::lower_length(length)),
            core::TableWidth::Percent {
                numerator,
                denominator,
            } => TableWidth::Percent {
                numerator,
                denominator,
            },
        }
    }

    fn lower_table_cell_margins(margins: core::TableCellMargins) -> TableCellMargins {
        let (top, right, bottom, left) = margins.into_parts();
        TableCellMargins::new(
            top.map(Self::lower_length),
            right.map(Self::lower_length),
            bottom.map(Self::lower_length),
            left.map(Self::lower_length),
        )
    }

    fn lower_table_borders(borders: core::TableBorders) -> TableBorders {
        let (top, left, bottom, right, inside_horizontal, inside_vertical) = borders.into_parts();
        TableBorders::new(
            top.map(Self::lower_paragraph_border),
            left.map(Self::lower_paragraph_border),
            bottom.map(Self::lower_paragraph_border),
            right.map(Self::lower_paragraph_border),
            inside_horizontal.map(Self::lower_paragraph_border),
            inside_vertical.map(Self::lower_paragraph_border),
        )
    }

    fn lower_table_cell_borders(borders: core::TableCellBorders) -> TableCellBorders {
        let (
            top,
            left,
            bottom,
            right,
            inside_horizontal,
            inside_vertical,
            diagonal_down,
            diagonal_up,
        ) = borders.into_parts();
        TableCellBorders::new(
            top.map(Self::lower_paragraph_border),
            left.map(Self::lower_paragraph_border),
            bottom.map(Self::lower_paragraph_border),
            right.map(Self::lower_paragraph_border),
            inside_horizontal.map(Self::lower_paragraph_border),
            inside_vertical.map(Self::lower_paragraph_border),
            diagonal_down.map(Self::lower_paragraph_border),
            diagonal_up.map(Self::lower_paragraph_border),
        )
    }

    fn lower_table_format(format: core::TableFormat) -> TableFormat {
        let (alignment, indent, direction, cell_spacing, cell_margins, borders, shading) =
            format.into_parts();
        TableFormat::new(
            alignment.map(|value| match value {
                core::TableAlignment::Start => TableAlignment::Start,
                core::TableAlignment::Center => TableAlignment::Center,
                core::TableAlignment::End => TableAlignment::End,
            }),
            indent.map(Self::lower_length),
            direction.map(|value| match value {
                core::TableDirection::Ltr => TableDirection::Ltr,
                core::TableDirection::Rtl => TableDirection::Rtl,
            }),
            cell_spacing.map(Self::lower_length),
            cell_margins.map(Self::lower_table_cell_margins),
            Self::lower_table_borders(borders),
            shading.map(Self::lower_paragraph_shading),
        )
    }

    fn lower_table_row_format(format: core::TableRowFormat) -> TableRowFormat {
        let (height, allow_split) = format.into_parts();
        TableRowFormat::new(
            height.map(|height| match height {
                core::TableRowHeight::AtLeast(value) => {
                    TableRowHeight::AtLeast(Self::lower_length(value))
                }
                core::TableRowHeight::Exact(value) => {
                    TableRowHeight::Exact(Self::lower_length(value))
                }
            }),
            allow_split,
        )
    }

    fn lower_table_cell_format(format: core::TableCellFormat) -> TableCellFormat {
        let (margins, borders, shading, vertical_alignment, text_direction, wrap, fit_text) =
            format.into_parts();
        TableCellFormat::new(
            margins.map(Self::lower_table_cell_margins),
            Self::lower_table_cell_borders(borders),
            shading.map(Self::lower_paragraph_shading),
            vertical_alignment.map(|value| match value {
                core::TableCellVerticalAlignment::Top => TableCellVerticalAlignment::Top,
                core::TableCellVerticalAlignment::Center => TableCellVerticalAlignment::Center,
                core::TableCellVerticalAlignment::Bottom => TableCellVerticalAlignment::Bottom,
            }),
            text_direction.map(|value| match value {
                core::ParagraphTextDirection::Horizontal => ParagraphTextDirection::Horizontal,
                core::ParagraphTextDirection::Vertical => ParagraphTextDirection::Vertical,
                core::ParagraphTextDirection::BottomToTop => ParagraphTextDirection::BottomToTop,
                core::ParagraphTextDirection::HorizontalRotated => {
                    ParagraphTextDirection::HorizontalRotated
                }
                core::ParagraphTextDirection::VerticalRotated => {
                    ParagraphTextDirection::VerticalRotated
                }
                core::ParagraphTextDirection::VerticalLeftToRightRotated => {
                    ParagraphTextDirection::VerticalLeftToRightRotated
                }
            }),
            wrap,
            fit_text,
        )
    }

    fn lower_table_row(
        row: core::TableRow,
        assets: &mut AssetCatalog,
        symbols: &SymbolCatalog,
        numberings: &NumberingCatalog,
        list_scope: &mut ListScope,
        flows: &mut FlowArena,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> TableRow {
        let (cells, format, control, origin) = row.into_parts();
        TableRow::new(
            cells
                .into_iter()
                .map(|cell| {
                    let (blocks, row_span, column_span, format, control, origin) =
                        cell.into_parts();
                    TableCell::new(
                        Self::lower_blocks(
                            blocks,
                            assets,
                            symbols,
                            numberings,
                            list_scope,
                            None,
                            flows,
                            diagnostics,
                        ),
                        row_span,
                        column_span,
                        Self::lower_table_cell_format(format),
                        control.map(Self::lower_content_control_properties),
                        origin,
                    )
                })
                .collect(),
            Self::lower_table_row_format(format),
            control.map(Self::lower_content_control_properties),
            origin,
        )
    }

    fn lower_content_control_properties(
        properties: core::ContentControlProperties,
    ) -> ContentControlProperties {
        let (
            id,
            alias,
            tag,
            lock,
            placeholder,
            temporary,
            appearance,
            color,
            binding,
            kind,
            _origin,
        ) = properties.into_parts();
        ContentControlProperties::new(
            id,
            alias,
            tag,
            match lock {
                core::ContentControlLock::Unlocked => ContentControlLock::Unlocked,
                core::ContentControlLock::Content => ContentControlLock::Content,
                core::ContentControlLock::Control => ContentControlLock::Control,
                core::ContentControlLock::Both => ContentControlLock::Both,
            },
            placeholder,
            temporary,
            appearance.map(|appearance| match appearance {
                core::ContentControlAppearance::BoundingBox => {
                    ContentControlAppearance::BoundingBox
                }
                core::ContentControlAppearance::Tags => ContentControlAppearance::Tags,
                core::ContentControlAppearance::Hidden => ContentControlAppearance::Hidden,
            }),
            color.map(|color| RgbColor::from_validated(color.value())),
            binding.map(Self::lower_data_binding),
            Self::lower_content_control_kind(kind),
        )
    }

    fn lower_data_binding(binding: core::DataBinding) -> DataBinding {
        let (store, xpath, prefix_mappings) = binding.into_parts();
        DataBinding::new(
            HirCustomXmlStoreId::from_index(store.index() as u32),
            xpath,
            prefix_mappings,
        )
    }

    fn lower_content_control_kind(kind: core::ContentControlKind) -> ContentControlKind {
        match kind {
            core::ContentControlKind::RichText { multiline } => {
                ContentControlKind::RichText { multiline }
            }
            core::ContentControlKind::PlainText { multiline } => {
                ContentControlKind::PlainText { multiline }
            }
            core::ContentControlKind::ComboBox { items, last_value } => {
                ContentControlKind::ComboBox {
                    items: Self::lower_choice_items(items),
                    last_value,
                }
            }
            core::ContentControlKind::DropDownList { items, last_value } => {
                ContentControlKind::DropDownList {
                    items: Self::lower_choice_items(items),
                    last_value,
                }
            }
            core::ContentControlKind::Date {
                full_date,
                date_format,
                language,
            } => ContentControlKind::Date {
                full_date,
                date_format,
                language,
            },
            core::ContentControlKind::Picture => ContentControlKind::Picture,
            core::ContentControlKind::Checkbox {
                checked,
                checked_symbol,
                checked_font,
                unchecked_symbol,
                unchecked_font,
            } => ContentControlKind::Checkbox {
                checked,
                checked_symbol,
                checked_font,
                unchecked_symbol,
                unchecked_font,
            },
            core::ContentControlKind::Group => ContentControlKind::Group,
            core::ContentControlKind::BuildingBlock {
                gallery,
                category,
                section_title,
                allow_insert_delete,
            } => ContentControlKind::BuildingBlock {
                gallery,
                category,
                section_title,
                allow_insert_delete,
            },
            core::ContentControlKind::Equation => ContentControlKind::Equation,
            core::ContentControlKind::Citation => ContentControlKind::Citation,
            core::ContentControlKind::Bibliography => ContentControlKind::Bibliography,
            core::ContentControlKind::RepeatingSection {
                section_title,
                allow_insert_delete,
            } => ContentControlKind::RepeatingSection {
                section_title,
                allow_insert_delete,
            },
            core::ContentControlKind::RepeatingSectionItem => {
                ContentControlKind::RepeatingSectionItem
            }
        }
    }

    fn lower_choice_items(items: Vec<core::ChoiceItem>) -> Vec<ChoiceItem> {
        items
            .into_iter()
            .map(|item| {
                let (display, value) = item.into_parts();
                ChoiceItem::new(display, value)
            })
            .collect()
    }

    fn lower_image_size(size: core::ImageSizeSpec) -> ImageSizeSpec {
        match size {
            core::ImageSizeSpec::Exact { width, height } => ImageSizeSpec::Exact {
                width: Self::lower_length(width),
                height: Self::lower_length(height),
            },
            core::ImageSizeSpec::FitWidth(width) => {
                ImageSizeSpec::FitWidth(Self::lower_length(width))
            }
            core::ImageSizeSpec::FitHeight(height) => {
                ImageSizeSpec::FitHeight(Self::lower_length(height))
            }
        }
    }

    fn lower_inline_sequence(
        sequence: core::InlineSequence,
        assets: &mut AssetCatalog,
        symbols: &SymbolCatalog,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> InlineSequence {
        let source_items = sequence.into_items();
        let mut items = Vec::with_capacity(source_items.len());
        for inline in source_items {
            let inline = match inline {
                core::Inline::Text(fragment) => {
                    let (text, provenance, origin) = fragment.into_parts();
                    Inline::Text(TextFragment::new(text, provenance, origin))
                }
                core::Inline::Strong { content, origin } => Inline::Strong {
                    content: Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                    origin,
                },
                core::Inline::Emphasis { content, origin } => Inline::Emphasis {
                    content: Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                    origin,
                },
                core::Inline::Underline { content, origin } => Inline::Underline {
                    content: Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                    origin,
                },
                core::Inline::Superscript { content, origin } => Inline::Superscript {
                    content: Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                    origin,
                },
                core::Inline::Subscript { content, origin } => Inline::Subscript {
                    content: Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                    origin,
                },
                core::Inline::Strikethrough { content, origin } => Inline::Strikethrough {
                    content: Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                    origin,
                },
                core::Inline::Span {
                    style,
                    properties,
                    content,
                    origin,
                } => Inline::Span {
                    style: style
                        .map(|style| CharacterStyleId::from_validated(style.index() as u32)),
                    properties: Self::lower_character_style_properties(properties),
                    content: Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                    origin,
                },
                core::Inline::Bookmark(bookmark) => {
                    let (id, content, origin) = bookmark.into_parts();
                    Inline::Bookmark(Bookmark::new(
                        HirBookmarkId::from_index(id.index()),
                        Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                        origin,
                    ))
                }
                core::Inline::Comment(comment) => {
                    let (id, content, origin) = comment.into_parts();
                    Inline::Comment(CommentRange::new(
                        HirCommentId::from_index(id.index()),
                        Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                        origin,
                    ))
                }
                core::Inline::Revision(revision) => {
                    let (id, content, origin) = revision.into_parts();
                    Inline::Revision(RevisionRange::new(
                        HirRevisionId::from_index(id.index()),
                        Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                        origin,
                    ))
                }
                core::Inline::Field(field) => {
                    let (kind, origin) = field.into_parts();
                    let kind = match kind {
                        core::InlineFieldKind::PageNumber => InlineFieldKind::PageNumber,
                        core::InlineFieldKind::PageCount => InlineFieldKind::PageCount,
                        core::InlineFieldKind::Reference {
                            target: name,
                            mode,
                            suppress_non_delimiters,
                            hyperlink,
                            cached_result,
                        } => {
                            let (name, name_origin) = name.into_parts();
                            let Some(id) = symbols.resolve_bookmark(&name) else {
                                diagnostics
                                    .push(Diagnostic::undefined_bookmark(&name, name_origin));
                                continue;
                            };
                            InlineFieldKind::Reference {
                                target: id,
                                mode: match mode {
                                    core::ReferenceMode::Text => ReferenceMode::Text,
                                    core::ReferenceMode::Number => ReferenceMode::Number,
                                    core::ReferenceMode::NumberNoContext => {
                                        ReferenceMode::NumberNoContext
                                    }
                                    core::ReferenceMode::NumberFull => ReferenceMode::NumberFull,
                                },
                                suppress_non_delimiters,
                                hyperlink,
                                cached_result,
                            }
                        }
                        core::InlineFieldKind::PageReference(name) => {
                            let (name, name_origin) = name.into_parts();
                            let Some(id) = symbols.resolve_bookmark(&name) else {
                                diagnostics
                                    .push(Diagnostic::undefined_bookmark(&name, name_origin));
                                continue;
                            };
                            InlineFieldKind::PageReference(id)
                        }
                        core::InlineFieldKind::StyleReference {
                            target,
                            include_number,
                        } => InlineFieldKind::StyleReference {
                            target: match target {
                                core::StyleRefTarget::Normal => StyleRefTarget::Normal,
                                core::StyleRefTarget::Heading(level) => {
                                    StyleRefTarget::Heading(level)
                                }
                                core::StyleRefTarget::Custom(id) => {
                                    StyleRefTarget::Custom(Self::lower_style_id(id))
                                }
                            },
                            include_number,
                        },
                        core::InlineFieldKind::StyleReferenceChapter {
                            level,
                            cached_result,
                        } => InlineFieldKind::StyleReferenceChapter {
                            level,
                            cached_result,
                        },
                        core::InlineFieldKind::Seq {
                            identifier,
                            format,
                            reset_at_heading,
                            restart,
                            cached_result,
                        } => InlineFieldKind::Seq {
                            identifier,
                            format: match format {
                                core::SeqNumberFormat::Arabic => SeqNumberFormat::Arabic,
                                core::SeqNumberFormat::UpperRoman => SeqNumberFormat::UpperRoman,
                                core::SeqNumberFormat::LowerRoman => SeqNumberFormat::LowerRoman,
                                core::SeqNumberFormat::UpperLetter => SeqNumberFormat::UpperLetter,
                                core::SeqNumberFormat::LowerLetter => SeqNumberFormat::LowerLetter,
                            },
                            reset_at_heading,
                            restart,
                            cached_result,
                        },
                    };
                    Inline::Field(InlineFieldIntent::new(kind, origin))
                }
                core::Inline::NoteReference(reference) => {
                    Inline::NoteReference(NoteReference::new(
                        HirNoteId::from_index(reference.note().index()),
                        reference.origin(),
                    ))
                }
                core::Inline::ContentControl(control) => {
                    let (properties, content, origin) = control.into_parts();
                    Inline::ContentControl(InlineContentControl::new(
                        Self::lower_content_control_properties(properties),
                        Self::lower_inline_sequence(content, assets, symbols, diagnostics),
                        origin,
                    ))
                }
                core::Inline::Break { kind, origin } => Inline::Break {
                    kind: match kind {
                        core::InlineBreakKind::Line { clear } => InlineBreakKind::Line {
                            clear: clear.map(|value| match value {
                                core::BreakClear::None => BreakClear::None,
                                core::BreakClear::Left => BreakClear::Left,
                                core::BreakClear::Right => BreakClear::Right,
                                core::BreakClear::All => BreakClear::All,
                            }),
                        },
                        core::InlineBreakKind::Page => InlineBreakKind::Page,
                        core::InlineBreakKind::Column => InlineBreakKind::Column,
                    },
                    origin,
                },
                core::Inline::Tab { origin } => Inline::Tab { origin },
                core::Inline::Symbol(symbol) => {
                    let (font, char_code, origin) = symbol.into_parts();
                    let (text, provenance, font_origin) = font.into_parts();
                    Inline::Symbol(InlineSymbol::new(
                        TextFragment::new(text, provenance, font_origin),
                        char_code,
                        origin,
                    ))
                }
                core::Inline::Link(link) => {
                    let (target, tooltip, content, origin) = link.into_parts();
                    let content =
                        Self::lower_inline_sequence(content, assets, symbols, diagnostics);
                    let tooltip = tooltip.map(|fragment| {
                        let (text, provenance, origin) = fragment.into_parts();
                        TextFragment::new(text, provenance, origin)
                    });
                    let target = match target {
                        core::LinkTarget::Url(fragment) => {
                            let (text, provenance, origin) = fragment.into_parts();
                            LinkTarget::External(TextFragment::new(text, provenance, origin))
                        }
                        core::LinkTarget::Bookmark(name) => {
                            let (name, name_origin) = name.into_parts();
                            let Some(id) = symbols.resolve_bookmark(&name) else {
                                diagnostics
                                    .push(Diagnostic::undefined_bookmark(&name, name_origin));
                                continue;
                            };
                            LinkTarget::Internal(id)
                        }
                    };
                    Inline::Link(Hyperlink::new(target, tooltip, content, origin))
                }
                core::Inline::Image(image) => {
                    let (source, source_origin, size, alt_text, image_origin) = image.into_parts();
                    let asset = assets.register(source, source_origin);
                    let (text, provenance, text_origin) = alt_text.into_parts();
                    Inline::Image(InlineFigure::new(
                        asset,
                        Self::lower_image_size(size),
                        TextFragment::new(text, provenance, text_origin),
                        image_origin,
                    ))
                }
                core::Inline::Math(math) => {
                    let (expression, display, font_size, color, math_origin) = math.into_parts();
                    Inline::Math(InlineMath::new(
                        expression,
                        display,
                        font_size.map(|s| FontSize::from_validated(s.half_points())),
                        color.map(|c| RgbColor::from_validated(c.value())),
                        math_origin,
                    ))
                }
                core::Inline::Cite(_) => {
                    unreachable!("citations are resolved before HIR lowering")
                }
            };
            items.push(inline);
        }
        InlineSequence::new(items)
    }
}
