use crate::core;
use crate::diagnostic::Diagnostic;
use crate::source::ParagraphSyntaxOrigin;

use super::{
    AssetCatalog, BaselineOffset, BaselinePosition, Block, BlockContentControl, Bookmark,
    BookmarkSymbol, BorderSize, BorderSpace, BorderStyle, CharSpacing, CharacterIndent,
    CharacterStyle, CharacterStyleId, CharacterStyleProperties, ChoiceItem, ColorIntent,
    ColumnCount, ColumnLayout, Comment, CommentAuthor, CommentCatalog, CommentRange,
    ContentControlAppearance, ContentControlKind, ContentControlLock, ContentControlProperties,
    CustomXmlCatalog, CustomXmlPayload, CustomXmlStore, DataBinding, Document, DocumentParts,
    EmphasisMark, Figure, Flow, FlowArena, FontFamilyIntent, FontFamilyPlan, FontProperties,
    FontScalePercent, FontSize, HeaderFooterBinding, HeaderFooterKind, HeaderFooterSlot,
    HighlightColor, HirBookmarkId, HirCommentId, HirCustomXmlStoreId, HirNoteId, HirRevisionId,
    HyphenationMode, Inline, InlineContentControl, InlineFieldIntent, InlineFieldKind,
    InlineSequence, Kerning, LanguageTag, Length, LengthUnit, LineNumberCountBy, LineNumberRestart,
    LineNumberStart, LineNumbering, LineSpacing, ListBlock, ListItem, ListKind, ListStart,
    Metadata, Note, NoteCatalog, NoteKind, NoteReference, OutlineLevel, PageIntent, PageMargins,
    PageOrientation, PageSetup, PageSize, PageSizePreset, Paragraph, ParagraphAlignment,
    ParagraphBorder, ParagraphBorders, ParagraphColor, ParagraphDirection, ParagraphFormat,
    ParagraphIndentation, ParagraphLineNumbering, ParagraphOutlineLevel, ParagraphPagination,
    ParagraphRole, ParagraphShading, ParagraphSpacing, ParagraphStyle, ParagraphStyleBase,
    ParagraphStyleId, ParagraphStyleProperties, ParagraphTextDirection, ParagraphTypography,
    Region, RegionCatalog, Revision, RevisionCatalog, RevisionKind, RevisionRange, RgbColor,
    Section, SectionFormat, ShadingPattern, SignedLength, StyleCatalog, SymbolCatalog,
    TabAlignment, TabLeader, TabStop, Table, TableAlignment, TableBorders, TableCell,
    TableCellBorders, TableCellFormat, TableCellMargins, TableCellVerticalAlignment,
    TableDirection, TableFormat, TableLayout, TableOfContentsIntent, TableRow, TableRowFormat,
    TableRowHeight, TableWidth, TextAlignment, TextFragment, Textbox, TextboxHorizontalRelativeTo,
    TextboxMargins, TextboxVerticalRelativeTo, TextboxWrap, Theme, TocLevelRange, UnderlineColor,
    UnderlineStyle,
};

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
            theme,
            styles,
            notes: source_notes,
            bookmarks: source_bookmarks,
            comments: source_comments,
            revisions: source_revisions,
            custom_xml: source_custom_xml,
            origin,
            syntax,
        } = self.document.into_parts();
        let metadata = metadata.map(Self::lower_metadata);
        let theme = theme.map(Self::lower_theme);
        let styles = Self::lower_styles(styles);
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
            let blocks =
                Self::lower_blocks(blocks, &mut assets, &symbols, &mut flows, &mut diagnostics);
            let content = flows.register(Flow::new(blocks, note_origin));
            let id = notes.register(Note::new(kind, content, note_origin));
            debug_assert_eq!(id, HirNoteId::from_index(index));
        }
        let mut comments = CommentCatalog::new();
        for (index, source_comment) in source_comments.into_comments().into_iter().enumerate() {
            let (author, blocks, comment_origin) = source_comment.into_parts();
            let (name, initials) = author.into_parts();
            let blocks =
                Self::lower_blocks(blocks, &mut assets, &symbols, &mut flows, &mut diagnostics);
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
        let mut sections = Vec::with_capacity(source_sections.len());
        for section in source_sections {
            let (blocks, source_regions, format, explicit, section_origin) = section.into_parts();
            let (page, columns, line_numbering) = format.into_parts();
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
            let format = SectionFormat::new(page, columns, line_numbering);
            let blocks =
                Self::lower_blocks(blocks, &mut assets, &symbols, &mut flows, &mut diagnostics);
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
                let blocks =
                    Self::lower_blocks(blocks, &mut assets, &symbols, &mut flows, &mut diagnostics);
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
            theme,
            styles,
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

    fn lower_blocks(
        blocks: Vec<core::Block>,
        assets: &mut AssetCatalog,
        symbols: &SymbolCatalog,
        flows: &mut FlowArena,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<Block> {
        let mut lowered = Vec::with_capacity(blocks.len());
        for block in blocks {
            let block = match block {
                core::Block::Paragraph(paragraph) => {
                    let (content, style, direct, origin, syntax) = paragraph.into_parts();
                    Block::Paragraph(Paragraph::new(
                        Self::lower_inline_sequence(content, symbols, diagnostics),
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
                        Self::lower_inline_sequence(content, symbols, diagnostics),
                        ParagraphRole::Heading(OutlineLevel::from_validated(level.value())),
                        None,
                        ParagraphFormat::default(),
                        origin,
                        ParagraphSyntaxOrigin::Heading(syntax),
                    ))
                }
                core::Block::List(list) => {
                    let (kind, start, items, origin, syntax) = list.into_parts();
                    let kind = match kind {
                        core::ListKind::Unordered => ListKind::Unordered,
                        core::ListKind::Ordered => ListKind::Ordered,
                    };
                    let items = items
                        .into_iter()
                        .map(|item| {
                            let (content, origin) = item.into_parts();
                            ListItem::new(
                                Self::lower_inline_sequence(content, symbols, diagnostics),
                                origin,
                            )
                        })
                        .collect();
                    Block::List(ListBlock::new(
                        kind,
                        ListStart::from_validated(start.value()),
                        items,
                        origin,
                        syntax,
                    ))
                }
                core::Block::Table(table) => {
                    let (layout, width, columns, format, header, rows, origin) = table.into_parts();
                    let header = header
                        .map(|row| Self::lower_table_row(row, assets, symbols, flows, diagnostics));
                    let rows = rows
                        .into_iter()
                        .map(|row| Self::lower_table_row(row, assets, symbols, flows, diagnostics))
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
                    let (source, source_origin, width, height, alt_text, image_origin) =
                        image.into_parts();
                    let asset = assets.register(source, source_origin);
                    let (text, provenance, text_origin) = alt_text.into_parts();
                    Block::Figure(Figure::new(
                        asset,
                        Self::lower_length(width),
                        Self::lower_length(height),
                        TextFragment::new(text, provenance, text_origin),
                        image_origin,
                    ))
                }
                core::Block::Textbox(textbox) => {
                    Self::lower_textbox(textbox, assets, symbols, flows, diagnostics)
                }
                core::Block::ContentControl(control) => {
                    Self::lower_block_content_control(control, assets, symbols, flows, diagnostics)
                }
                core::Block::TableOfContents(toc) => {
                    let (levels, include_page_numbers, hyperlinks, origin) = toc.into_parts();
                    let (start, end) = levels.into_parts();
                    Block::TableOfContents(TableOfContentsIntent::new(
                        TocLevelRange::from_validated(start, end),
                        include_page_numbers,
                        hyperlinks,
                        origin,
                    ))
                }
            };
            lowered.push(block);
        }
        lowered
    }

    fn lower_block_content_control(
        control: core::BlockContentControl,
        assets: &mut AssetCatalog,
        symbols: &SymbolCatalog,
        flows: &mut FlowArena,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Block {
        let (properties, blocks, origin) = control.into_parts();
        let inner_blocks = Self::lower_blocks(blocks, assets, symbols, flows, diagnostics);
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
        let inner_blocks = Self::lower_blocks(blocks, assets, symbols, flows, diagnostics);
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
        let (source_paragraphs, source_characters) = styles.into_parts();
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
        StyleCatalog::new(paragraph_styles, character_styles)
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
        let indentation = ParagraphIndentation::from_validated(
            start.map(Self::lower_length),
            start_chars.map(|value| CharacterIndent::from_validated(value.value())),
            end.map(Self::lower_length),
            end_chars.map(|value| CharacterIndent::from_validated(value.value())),
            first_line.map(Self::lower_length),
            first_line_chars.map(|value| CharacterIndent::from_validated(value.value())),
            hanging.map(Self::lower_length),
            hanging_chars.map(|value| CharacterIndent::from_validated(value.value())),
        );
        let (before, after, line) = spacing.into_parts();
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
        let spacing = ParagraphSpacing::from_validated(
            before.map(Self::lower_length),
            after.map(Self::lower_length),
            line,
        );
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
                core::BorderStyle::Double => BorderStyle::Double,
                core::BorderStyle::Dotted => BorderStyle::Dotted,
                core::BorderStyle::Dashed => BorderStyle::Dashed,
                core::BorderStyle::Thick => BorderStyle::Thick,
                core::BorderStyle::Wave => BorderStyle::Wave,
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
                        Self::lower_blocks(blocks, assets, symbols, flows, diagnostics),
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

    fn lower_inline_sequence(
        sequence: core::InlineSequence,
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
                    content: Self::lower_inline_sequence(content, symbols, diagnostics),
                    origin,
                },
                core::Inline::Emphasis { content, origin } => Inline::Emphasis {
                    content: Self::lower_inline_sequence(content, symbols, diagnostics),
                    origin,
                },
                core::Inline::Underline { content, origin } => Inline::Underline {
                    content: Self::lower_inline_sequence(content, symbols, diagnostics),
                    origin,
                },
                core::Inline::Superscript { content, origin } => Inline::Superscript {
                    content: Self::lower_inline_sequence(content, symbols, diagnostics),
                    origin,
                },
                core::Inline::Subscript { content, origin } => Inline::Subscript {
                    content: Self::lower_inline_sequence(content, symbols, diagnostics),
                    origin,
                },
                core::Inline::Strikethrough { content, origin } => Inline::Strikethrough {
                    content: Self::lower_inline_sequence(content, symbols, diagnostics),
                    origin,
                },
                core::Inline::Span {
                    style,
                    content,
                    origin,
                } => Inline::Span {
                    style: CharacterStyleId::from_validated(style.index() as u32),
                    content: Self::lower_inline_sequence(content, symbols, diagnostics),
                    origin,
                },
                core::Inline::Bookmark(bookmark) => {
                    let (id, content, origin) = bookmark.into_parts();
                    Inline::Bookmark(Bookmark::new(
                        HirBookmarkId::from_index(id.index()),
                        Self::lower_inline_sequence(content, symbols, diagnostics),
                        origin,
                    ))
                }
                core::Inline::Comment(comment) => {
                    let (id, content, origin) = comment.into_parts();
                    Inline::Comment(CommentRange::new(
                        HirCommentId::from_index(id.index()),
                        Self::lower_inline_sequence(content, symbols, diagnostics),
                        origin,
                    ))
                }
                core::Inline::Revision(revision) => {
                    let (id, content, origin) = revision.into_parts();
                    Inline::Revision(RevisionRange::new(
                        HirRevisionId::from_index(id.index()),
                        Self::lower_inline_sequence(content, symbols, diagnostics),
                        origin,
                    ))
                }
                core::Inline::Field(field) => {
                    let (kind, origin) = field.into_parts();
                    let kind = match kind {
                        core::InlineFieldKind::PageNumber => InlineFieldKind::PageNumber,
                        core::InlineFieldKind::PageCount => InlineFieldKind::PageCount,
                        core::InlineFieldKind::Reference(name) => {
                            let (name, name_origin) = name.into_parts();
                            let Some(id) = symbols.resolve_bookmark(&name) else {
                                diagnostics
                                    .push(Diagnostic::undefined_bookmark(&name, name_origin));
                                continue;
                            };
                            InlineFieldKind::Reference(id)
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
                        Self::lower_inline_sequence(content, symbols, diagnostics),
                        origin,
                    ))
                }
            };
            items.push(inline);
        }
        InlineSequence::new(items)
    }
}
