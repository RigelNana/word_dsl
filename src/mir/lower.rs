use crate::asset::AssetStore;
use crate::diagnostic::Diagnostic;
use crate::hir;
use crate::source::{ParagraphSyntaxOrigin, SourceSpan};

use super::{
    AlternativeText, Block, CorePropertiesPlan, Document, DrawingParagraph, Emu, EmuSize,
    ImageFormat, ImageResourceCatalog, LanguageTag, NumberingCatalog, NumberingKind, Paragraph,
    ParagraphProperties, PropertyText, Run, RunProperties, Section, SectionBreakKind,
    SectionPropertiesPlan, Story, Table, TableCell, TableGrid, TableRow, TocOptions, Twips,
    WordBaselinePosition, WordColor, WordColorIntent, WordColumnPlan, WordEmphasisMark,
    WordFieldPlan, WordFontFamilyIntent, WordFontSize, WordPageMargins, WordPagePlan, WordPageSize,
    WordParagraphAlignment, WordParagraphStyle, WordParagraphStyleBase, WordParagraphStyleId,
    WordParagraphStyleProperties, WordStyleCatalog, WordStyleFont, WordTheme, WordUnderlineStyle,
};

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
        let (hir_sections, metadata, theme, styles, hir_assets, origin, syntax) =
            self.document.into_parts();
        let core_properties = metadata.map(Self::lower_core_properties);
        let theme = theme.map(Self::lower_theme);
        let paragraph_styles = Self::lower_styles(styles);
        let mut images = ImageResourceCatalog::new();
        let mut resource_by_asset = Vec::new();
        let mut diagnostics = Vec::new();
        for asset in hir_assets.into_assets() {
            let (source, asset_origin) = asset.into_parts();
            let resource = match assets.load(&source) {
                Ok(bytes) => match ImageFormat::detect(&bytes) {
                    Some(format) => Some(images.register(bytes, format, asset_origin)),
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

        let mut includes_headings = false;
        let mut numbering = NumberingCatalog::new();
        let mut sections = Vec::with_capacity(hir_sections.len());
        for section in hir_sections {
            let (hir_blocks, page, columns, explicit, section_origin) = section.into_parts();
            let mut blocks = Vec::new();
            for block in hir_blocks {
                match block {
                    hir::Block::Paragraph(paragraph) => {
                        let (content, role, style, paragraph_origin, paragraph_syntax) =
                            paragraph.into_parts();
                        let properties = match role {
                            hir::ParagraphRole::Body => {
                                style.map_or_else(ParagraphProperties::default, |style| {
                                    ParagraphProperties::custom_style(Self::lower_style_id(style))
                                })
                            }
                            hir::ParagraphRole::Heading(level) => {
                                includes_headings = true;
                                ParagraphProperties::heading(level.value())
                            }
                        };
                        blocks.push(Block::Paragraph(Self::lower_paragraph(
                            content,
                            properties,
                            paragraph_origin,
                            paragraph_syntax,
                        )));
                    }
                    hir::Block::List(list) => {
                        let (kind, start, items, _list_origin, list_syntax) = list.into_parts();
                        let kind = match kind {
                            hir::ListKind::Unordered => NumberingKind::Bullet,
                            hir::ListKind::Ordered => NumberingKind::Decimal,
                        };
                        let reference = numbering.register_list(kind, start.value());
                        for item in items {
                            let (content, item_origin) = item.into_parts();
                            blocks.push(Block::Paragraph(Self::lower_paragraph(
                                content,
                                ParagraphProperties::numbered(reference),
                                item_origin,
                                ParagraphSyntaxOrigin::ListItem(list_syntax),
                            )));
                        }
                    }
                    hir::Block::Table(table) => {
                        blocks.push(Block::Table(Self::lower_table(table)));
                    }
                    hir::Block::Figure(figure) => {
                        let (asset, width, height, alt_text, figure_origin) = figure.into_parts();
                        let Some(resource) =
                            resource_by_asset.get(asset.index()).copied().flatten()
                        else {
                            continue;
                        };
                        let (text, provenance, text_origin) = alt_text.into_parts();
                        blocks.push(Block::Drawing(DrawingParagraph::new(
                            resource,
                            EmuSize::new(Self::lower_emu(width), Self::lower_emu(height)),
                            AlternativeText::new(text, provenance, text_origin),
                            figure_origin,
                        )));
                    }
                    hir::Block::TableOfContents(toc) => {
                        let (levels, include_page_numbers, hyperlinks, toc_origin) =
                            toc.into_parts();
                        let (level_start, level_end) = levels.into_parts();
                        let field = WordFieldPlan::table_of_contents(
                            TocOptions::from_validated(
                                level_start,
                                level_end,
                                include_page_numbers,
                                hyperlinks,
                            ),
                            toc_origin,
                        );
                        blocks.push(Block::Paragraph(Paragraph::new(
                            vec![Run::field(
                                field,
                                RunProperties::default(),
                                Some(toc_origin),
                            )],
                            ParagraphProperties::default(),
                            toc_origin,
                            ParagraphSyntaxOrigin::TableOfContents,
                        )));
                    }
                }
            }
            let properties = explicit.then(|| Self::lower_section_properties(page, columns));
            sections.push(Section::new(Story::new(blocks), properties, section_origin));
        }
        if diagnostics.is_empty() {
            Ok(Document::new(
                core_properties,
                sections,
                WordStyleCatalog::new(includes_headings, theme, paragraph_styles),
                numbering,
                images,
                origin,
                syntax,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_section_properties(
        page: hir::PageIntent,
        columns: Option<hir::ColumnCount>,
    ) -> SectionPropertiesPlan {
        let page = match page {
            hir::PageIntent::ConsumerDefault => None,
            hir::PageIntent::Preset { size, margins } => {
                let size = match size {
                    hir::PageSizePreset::A4 => {
                        WordPageSize::new(Twips::from_rounded(11_906), Twips::from_rounded(16_838))
                    }
                };
                let (top, right, bottom, left) = margins.into_parts();
                Some(WordPagePlan::new(
                    size,
                    WordPageMargins::new(
                        Self::lower_twips(top),
                        Self::lower_twips(right),
                        Self::lower_twips(bottom),
                        Self::lower_twips(left),
                    ),
                ))
            }
        };
        let columns = columns.map(|value| WordColumnPlan::from_validated(value.value()));
        SectionPropertiesPlan::new(page, columns, SectionBreakKind::NextPage)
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

    fn lower_styles(styles: hir::StyleCatalog) -> Vec<WordParagraphStyle> {
        styles
            .into_paragraph_styles()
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
            .collect()
    }

    fn lower_style_properties(
        properties: hir::ParagraphStyleProperties,
    ) -> WordParagraphStyleProperties {
        let (font, color, alignment, before, after, keep_next, keep_together) =
            properties.into_parts();
        let (family, size, bold, italic, underline, baseline, strikethrough, emphasis_mark) =
            font.into_parts();
        let family = family.map(|family| match family {
            hir::FontFamilyIntent::Literal(value) => {
                WordFontFamilyIntent::Literal(Self::lower_property_text(value))
            }
            hir::FontFamilyIntent::ThemeMajor => WordFontFamilyIntent::ThemeMajor,
            hir::FontFamilyIntent::ThemeMinor => WordFontFamilyIntent::ThemeMinor,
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
        let font = WordStyleFont::new((
            family,
            size.map(|value| WordFontSize::from_validated(value.half_points())),
            bold,
            italic,
            underline,
            baseline,
            strikethrough,
            emphasis_mark,
        ));
        let color = color.map(|color| match color {
            hir::ColorIntent::Rgb(value) => {
                WordColorIntent::Rgb(WordColor::from_validated(value.value()))
            }
            hir::ColorIntent::ThemePrimary => WordColorIntent::ThemePrimary,
        });
        let alignment = alignment.map(|alignment| match alignment {
            hir::ParagraphAlignment::Left => WordParagraphAlignment::Left,
            hir::ParagraphAlignment::Center => WordParagraphAlignment::Center,
            hir::ParagraphAlignment::Right => WordParagraphAlignment::Right,
            hir::ParagraphAlignment::Justified => WordParagraphAlignment::Justified,
        });
        WordParagraphStyleProperties::new(
            font,
            color,
            alignment,
            before.map(Self::lower_twips),
            after.map(Self::lower_twips),
            keep_next,
            keep_together,
        )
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

    fn lower_property_text(value: hir::TextFragment) -> PropertyText {
        let (text, provenance, origin) = value.into_parts();
        PropertyText::new(text, provenance, origin)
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

    fn lower_table(table: hir::Table) -> Table {
        let (columns, header, rows, origin) = table.into_parts();
        let columns: Vec<_> = columns
            .into_iter()
            .map(|length| {
                let (numerator, denominator, unit) = length.into_parts();
                Twips::from_rounded(
                    Self::length_to_twips(numerator, denominator, unit)
                        .expect("Surface validation guarantees representable table widths"),
                )
            })
            .collect();
        let width = columns
            .iter()
            .try_fold(0_u32, |total, column| total.checked_add(column.value()))
            .map(Twips::from_rounded)
            .expect("Surface validation guarantees a representable total table width");
        let header = header.map(|row| Self::lower_table_row(row, &columns));
        let rows = rows
            .into_iter()
            .map(|row| Self::lower_table_row(row, &columns))
            .collect();
        Table::new(width, TableGrid::new(columns), header, rows, origin)
    }

    fn lower_table_row(row: hir::TableRow, columns: &[Twips]) -> TableRow {
        let (cells, origin) = row.into_parts();
        let cells = cells
            .into_iter()
            .zip(columns.iter().copied())
            .map(|(cell, width)| {
                let (content, cell_origin) = cell.into_parts();
                let paragraph = Self::lower_paragraph(
                    content,
                    ParagraphProperties::default(),
                    cell_origin,
                    ParagraphSyntaxOrigin::TableCell,
                );
                TableCell::new(width, paragraph, cell_origin)
            })
            .collect();
        TableRow::new(cells, origin)
    }

    fn length_to_twips(numerator: u128, denominator: u128, unit: hir::LengthUnit) -> Option<u32> {
        let (factor_numerator, factor_denominator) = match unit {
            hir::LengthUnit::Points => (20_u128, 1_u128),
            hir::LengthUnit::Millimeters => (7_200, 127),
            hir::LengthUnit::Centimeters => (72_000, 127),
            hir::LengthUnit::Inches => (1_440, 1),
        };
        let rounded =
            Self::round_scaled(numerator, denominator, factor_numerator, factor_denominator)?;
        let rounded = u32::try_from(rounded).ok()?;
        (rounded > 0).then_some(rounded)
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

    fn lower_paragraph(
        content: hir::InlineSequence,
        properties: ParagraphProperties,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Paragraph {
        let mut runs = Vec::new();
        Self::lower_inline_sequence(content, RunProperties::default(), None, &mut runs);
        Paragraph::new(runs, properties, origin, syntax)
    }

    fn lower_inline_sequence(
        sequence: hir::InlineSequence,
        properties: RunProperties,
        style_origin: Option<SourceSpan>,
        runs: &mut Vec<Run>,
    ) {
        for inline in sequence.into_items() {
            match inline {
                hir::Inline::Text(fragment) => {
                    let (text, provenance, text_origin) = fragment.into_parts();
                    if text.is_empty() {
                        continue;
                    }
                    let origin = Self::cover_origins(text_origin, style_origin);
                    let run = Run::new(text, properties, provenance, origin);
                    if let Some(previous) = runs.last_mut().filter(|previous| {
                        previous.is_text() && previous.properties() == properties
                    }) {
                        previous.append(run);
                    } else {
                        runs.push(run);
                    }
                }
                hir::Inline::Strong { content, origin } => Self::lower_inline_sequence(
                    content,
                    properties.with_bold(),
                    Self::cover_origins(style_origin, Some(origin)),
                    runs,
                ),
                hir::Inline::Emphasis { content, origin } => Self::lower_inline_sequence(
                    content,
                    properties.with_italic(),
                    Self::cover_origins(style_origin, Some(origin)),
                    runs,
                ),
                hir::Inline::Underline { content, origin } => Self::lower_inline_sequence(
                    content,
                    properties.with_underline(),
                    Self::cover_origins(style_origin, Some(origin)),
                    runs,
                ),
                hir::Inline::Superscript { content, origin } => Self::lower_inline_sequence(
                    content,
                    properties.with_superscript(),
                    Self::cover_origins(style_origin, Some(origin)),
                    runs,
                ),
                hir::Inline::Subscript { content, origin } => Self::lower_inline_sequence(
                    content,
                    properties.with_subscript(),
                    Self::cover_origins(style_origin, Some(origin)),
                    runs,
                ),
                hir::Inline::Strikethrough { content, origin } => Self::lower_inline_sequence(
                    content,
                    properties.with_strikethrough(),
                    Self::cover_origins(style_origin, Some(origin)),
                    runs,
                ),
                hir::Inline::Field(field) => {
                    let (kind, field_origin) = field.into_parts();
                    let plan = match kind {
                        hir::InlineFieldKind::PageNumber => {
                            WordFieldPlan::page_number(field_origin)
                        }
                        hir::InlineFieldKind::PageCount => WordFieldPlan::page_count(field_origin),
                    };
                    runs.push(Run::field(
                        plan,
                        properties,
                        Self::cover_origins(Some(field_origin), style_origin),
                    ));
                }
            }
        }
    }

    fn cover_origins(left: Option<SourceSpan>, right: Option<SourceSpan>) -> Option<SourceSpan> {
        match (left, right) {
            (Some(left), Some(right)) => Some(left.cover(right)),
            (Some(origin), None) | (None, Some(origin)) => Some(origin),
            (None, None) => None,
        }
    }
}
