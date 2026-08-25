use crate::core;
use crate::source::ParagraphSyntaxOrigin;

use super::{
    AssetCatalog, Block, ColumnCount, Document, Figure, Inline, InlineFieldIntent, InlineFieldKind,
    InlineSequence, LanguageTag, Length, LengthUnit, ListBlock, ListItem, ListKind, ListStart,
    Metadata, OutlineLevel, PageIntent, PageMargins, PageSizePreset, Paragraph, ParagraphRole,
    Section, Table, TableCell, TableOfContentsIntent, TableRow, TextFragment, TocLevelRange,
};

pub(crate) struct CoreLower {
    document: core::Document,
}

impl CoreLower {
    pub(crate) const fn new(document: core::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Document {
        let (sections, metadata, origin, syntax) = self.document.into_parts();
        let metadata = metadata.map(Self::lower_metadata);
        let mut assets = AssetCatalog::new();
        let sections = sections
            .into_iter()
            .map(|section| Self::lower_section(section, &mut assets))
            .collect();
        Document::new(metadata, sections, assets, origin, syntax)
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
                    let (content, origin, syntax) = paragraph.into_parts();
                    Block::Paragraph(Paragraph::new(
                        Self::lower_inline_sequence(content),
                        ParagraphRole::Body,
                        origin,
                        syntax,
                    ))
                }
                core::Block::Heading(heading) => {
                    let (level, content, origin, syntax) = heading.into_parts();
                    Block::Paragraph(Paragraph::new(
                        Self::lower_inline_sequence(content),
                        ParagraphRole::Heading(OutlineLevel::from_validated(level.value())),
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
                    let (columns, header, rows, origin) = table.into_parts();
                    Block::Table(Table::new(
                        columns.into_iter().map(Self::lower_length).collect(),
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

    fn lower_table_row(row: core::TableRow) -> TableRow {
        let (cells, origin) = row.into_parts();
        TableRow::new(
            cells
                .into_iter()
                .map(|cell| {
                    let (content, origin) = cell.into_parts();
                    TableCell::new(Self::lower_inline_sequence(content), origin)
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
