use crate::core;
use crate::source::ParagraphSyntaxOrigin;

use super::{
    Block, Document, Inline, InlineSequence, Length, LengthUnit, ListBlock, ListItem, ListKind,
    ListStart, OutlineLevel, Paragraph, ParagraphRole, Table, TableCell, TableRow, TextFragment,
};

pub(crate) struct CoreLower {
    document: core::Document,
}

impl CoreLower {
    pub(crate) const fn new(document: core::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Document {
        let (section, origin, syntax) = self.document.into_parts();
        let (blocks, section_origin) = section.into_parts();
        let blocks = blocks
            .into_iter()
            .map(|block| match block {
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
                    let columns = columns
                        .into_iter()
                        .map(|length| {
                            let (numerator, denominator, unit) = length.into_parts();
                            let unit = match unit {
                                core::LengthUnit::Points => LengthUnit::Points,
                                core::LengthUnit::Millimeters => LengthUnit::Millimeters,
                                core::LengthUnit::Centimeters => LengthUnit::Centimeters,
                                core::LengthUnit::Inches => LengthUnit::Inches,
                            };
                            Length::from_validated(numerator, denominator, unit)
                        })
                        .collect();
                    Block::Table(Table::new(
                        columns,
                        header.map(Self::lower_table_row),
                        rows.into_iter().map(Self::lower_table_row).collect(),
                        origin,
                    ))
                }
            })
            .collect();
        Document::new(blocks, origin, section_origin, syntax)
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
                })
                .collect(),
        )
    }
}
