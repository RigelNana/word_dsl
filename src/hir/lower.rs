use crate::core;
use crate::source::ParagraphSyntaxOrigin;

use super::{
    AssetCatalog, BaselinePosition, Block, ColorIntent, ColumnCount, Document, EmphasisMark,
    Figure, FontFamilyIntent, FontProperties, FontSize, Inline, InlineFieldIntent, InlineFieldKind,
    InlineSequence, LanguageTag, Length, LengthUnit, LineSpacing, ListBlock, ListItem, ListKind,
    ListStart, Metadata, OutlineLevel, PageIntent, PageMargins, PageSizePreset, Paragraph,
    ParagraphAlignment, ParagraphFormat, ParagraphIndentation, ParagraphPagination, ParagraphRole,
    ParagraphSpacing, ParagraphStyle, ParagraphStyleBase, ParagraphStyleId,
    ParagraphStyleProperties, RgbColor, Section, StyleCatalog, TabAlignment, TabLeader, TabStop,
    Table, TableCell, TableLayout, TableOfContentsIntent, TableRow, TableWidth, TextFragment,
    Theme, TocLevelRange, UnderlineStyle,
};

pub(crate) struct CoreLower {
    document: core::Document,
}

impl CoreLower {
    pub(crate) const fn new(document: core::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Document {
        let (sections, metadata, theme, styles, origin, syntax) = self.document.into_parts();
        let metadata = metadata.map(Self::lower_metadata);
        let theme = theme.map(Self::lower_theme);
        let styles = Self::lower_styles(styles);
        let mut assets = AssetCatalog::new();
        let sections = sections
            .into_iter()
            .map(|section| Self::lower_section(section, &mut assets))
            .collect();
        Document::new(metadata, theme, styles, sections, assets, origin, syntax)
    }

    fn lower_section(section: core::Section, assets: &mut AssetCatalog) -> Section {
        let (blocks, page, columns, explicit, origin) = section.into_parts();
        let page = match page {
            None => PageIntent::ConsumerDefault,
            Some(page) => {
                let (size, margin) = page.into_parts();
                let size = match size {
                    core::PageSizePreset::A4 => PageSizePreset::A4,
                };
                let margin = Self::lower_length(margin);
                PageIntent::Preset {
                    size,
                    margins: PageMargins::uniform(margin),
                }
            }
        };
        let columns = columns.map(|value| ColumnCount::from_validated(value.value()));
        Section::new(
            Self::lower_blocks(blocks, assets),
            page,
            columns,
            explicit,
            origin,
        )
    }

    fn lower_blocks(blocks: Vec<core::Block>, assets: &mut AssetCatalog) -> Vec<Block> {
        let mut lowered = Vec::with_capacity(blocks.len());
        for block in blocks {
            let block = match block {
                core::Block::Paragraph(paragraph) => {
                    let (content, style, direct, origin, syntax) = paragraph.into_parts();
                    Block::Paragraph(Paragraph::new(
                        Self::lower_inline_sequence(content),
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
                        Self::lower_inline_sequence(content),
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
                            ListItem::new(Self::lower_inline_sequence(content), origin)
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
                    let (layout, width, columns, header, rows, origin) = table.into_parts();
                    Block::Table(Table::new(
                        layout.map(|layout| match layout {
                            core::TableLayout::Fixed => TableLayout::Fixed,
                            core::TableLayout::Autofit => TableLayout::Autofit,
                        }),
                        width.map(Self::lower_table_width),
                        columns.into_iter().map(Self::lower_table_width).collect(),
                        header.map(Self::lower_table_row),
                        rows.into_iter().map(Self::lower_table_row).collect(),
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
        StyleCatalog::new(
            styles
                .into_paragraph_styles()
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
                .collect(),
        )
    }

    fn lower_style_properties(
        properties: core::ParagraphStyleProperties,
    ) -> ParagraphStyleProperties {
        let (font, color, alignment, before, after, keep_next, keep_together) =
            properties.into_parts();
        let (family, size, bold, italic, underline, baseline, strikethrough, emphasis_mark) =
            font.into_parts();
        let family = family.map(|family| match family {
            core::FontFamilyIntent::Literal(value) => {
                FontFamilyIntent::Literal(Self::lower_text_fragment(value))
            }
            core::FontFamilyIntent::ThemeMajor => FontFamilyIntent::ThemeMajor,
            core::FontFamilyIntent::ThemeMinor => FontFamilyIntent::ThemeMinor,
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
        let font = FontProperties::new((
            family,
            size.map(|value| FontSize::from_validated(value.half_points())),
            bold,
            italic,
            underline,
            baseline,
            strikethrough,
            emphasis_mark,
        ));
        let color = color.map(|color| match color {
            core::ColorIntent::Rgb(value) => {
                ColorIntent::Rgb(RgbColor::from_validated(value.value()))
            }
            core::ColorIntent::ThemePrimary => ColorIntent::ThemePrimary,
        });
        let alignment = alignment.map(Self::lower_paragraph_alignment);
        ParagraphStyleProperties::new(
            font,
            color,
            alignment,
            before.map(Self::lower_length),
            after.map(Self::lower_length),
            keep_next,
            keep_together,
        )
    }

    fn lower_paragraph_format(format: core::ParagraphFormat) -> ParagraphFormat {
        let (alignment, indentation, spacing, pagination, tabs) = format.into_parts();
        let (keep_with_next, keep_together, widow_control, page_break_before) =
            pagination.into_parts();
        let (start, end, first_line, hanging) = indentation.into_parts();
        let indentation = ParagraphIndentation::from_validated(
            start.map(Self::lower_length),
            end.map(Self::lower_length),
            first_line.map(Self::lower_length),
            hanging.map(Self::lower_length),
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
            indentation,
            spacing,
            ParagraphPagination::from_validated(
                keep_with_next,
                keep_together,
                widow_control,
                page_break_before,
            ),
            tabs,
        )
    }

    fn lower_paragraph_alignment(alignment: core::ParagraphAlignment) -> ParagraphAlignment {
        match alignment {
            core::ParagraphAlignment::Left => ParagraphAlignment::Left,
            core::ParagraphAlignment::Center => ParagraphAlignment::Center,
            core::ParagraphAlignment::Right => ParagraphAlignment::Right,
            core::ParagraphAlignment::Justified => ParagraphAlignment::Justified,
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

    fn lower_table_row(row: core::TableRow) -> TableRow {
        let (cells, origin) = row.into_parts();
        TableRow::new(
            cells
                .into_iter()
                .map(|cell| {
                    let (content, row_span, column_span, origin) = cell.into_parts();
                    TableCell::new(
                        Self::lower_inline_sequence(content),
                        row_span,
                        column_span,
                        origin,
                    )
                })
                .collect(),
            origin,
        )
    }
    fn lower_inline_sequence(sequence: core::InlineSequence) -> InlineSequence {
        InlineSequence::new(
            sequence
                .into_items()
                .into_iter()
                .map(|inline| match inline {
                    core::Inline::Text(fragment) => {
                        let (text, provenance, origin) = fragment.into_parts();
                        Inline::Text(TextFragment::new(text, provenance, origin))
                    }
                    core::Inline::Strong { content, origin } => Inline::Strong {
                        content: Self::lower_inline_sequence(content),
                        origin,
                    },
                    core::Inline::Emphasis { content, origin } => Inline::Emphasis {
                        content: Self::lower_inline_sequence(content),
                        origin,
                    },
                    core::Inline::Underline { content, origin } => Inline::Underline {
                        content: Self::lower_inline_sequence(content),
                        origin,
                    },
                    core::Inline::Superscript { content, origin } => Inline::Superscript {
                        content: Self::lower_inline_sequence(content),
                        origin,
                    },
                    core::Inline::Subscript { content, origin } => Inline::Subscript {
                        content: Self::lower_inline_sequence(content),
                        origin,
                    },
                    core::Inline::Strikethrough { content, origin } => Inline::Strikethrough {
                        content: Self::lower_inline_sequence(content),
                        origin,
                    },
                    core::Inline::Field(field) => {
                        let (kind, origin) = field.into_parts();
                        let kind = match kind {
                            core::InlineFieldKind::PageNumber => InlineFieldKind::PageNumber,
                            core::InlineFieldKind::PageCount => InlineFieldKind::PageCount,
                        };
                        Inline::Field(InlineFieldIntent::new(kind, origin))
                    }
                })
                .collect(),
        )
    }
}
