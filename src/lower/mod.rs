use crate::diagnostic::Diagnostic;
use crate::lir::{
    AbstractNumberId, AbstractNumbering, BuiltinParagraphStyle, DocumentBlock, NumberId,
    NumberingInstance, NumberingKind, NumberingLevel, NumberingReference, PackagePlan, Paragraph,
    ParagraphProperties, Run, Table, TableCell, TableGrid, TableRow, Text, Twips, WordDocument,
    WordNumbering, WordOutlineLevel, WordStyles,
};
use crate::mir;

pub(crate) struct MirLower {
    document: mir::Document,
}

impl MirLower {
    pub(crate) const fn new(document: mir::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Result<PackagePlan, Vec<Diagnostic>> {
        let (section, style_catalog, numbering_catalog, document_origin, document_syntax) =
            self.document.into_parts();
        let (story, _section_origin) = section.into_parts();
        let mut blocks = Vec::new();
        let mut diagnostics = Vec::new();

        for block in story.into_blocks() {
            match block {
                mir::Block::Paragraph(paragraph) => blocks.push(DocumentBlock::Paragraph(
                    Self::lower_paragraph(paragraph, &mut diagnostics),
                )),
                mir::Block::Table(table) => blocks.push(DocumentBlock::Table(Self::lower_table(
                    table,
                    &mut diagnostics,
                ))),
            }
        }

        let (definitions, instances) = numbering_catalog.into_parts();
        let numbering = if definitions.is_empty() {
            None
        } else {
            let definitions = definitions
                .into_iter()
                .map(|definition| {
                    let (id, kind) = definition.into_parts();
                    let kind = match kind {
                        mir::NumberingKind::Bullet => NumberingKind::Bullet,
                        mir::NumberingKind::Decimal => NumberingKind::Decimal,
                    };
                    AbstractNumbering::new(AbstractNumberId::from_index(id.index()), kind)
                })
                .collect();
            let instances = instances
                .into_iter()
                .map(|instance| {
                    let (id, definition, start_override) = instance.into_parts();
                    NumberingInstance::new(
                        NumberId::from_instance_index(id.index()),
                        AbstractNumberId::from_index(definition.index()),
                        start_override,
                    )
                })
                .collect();
            Some(WordNumbering::new(definitions, instances))
        };
        if diagnostics.is_empty() {
            Ok(PackagePlan::from_source(
                WordDocument::from_blocks(blocks),
                style_catalog
                    .includes_headings()
                    .then_some(WordStyles::with_headings()),
                numbering,
                document_origin,
                document_syntax,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_table(table: mir::Table, diagnostics: &mut Vec<Diagnostic>) -> Table {
        let (width, grid, header, rows, origin) = table.into_parts();
        let grid = TableGrid::from_validated(
            grid.into_columns()
                .into_iter()
                .map(|column| Twips::from_validated(column.value()))
                .collect(),
        );
        let header = header.map(|row| Self::lower_table_row(row, diagnostics));
        let rows = rows
            .into_iter()
            .map(|row| Self::lower_table_row(row, diagnostics))
            .collect();
        Table::from_source(
            Twips::from_validated(width.value()),
            grid,
            header,
            rows,
            origin,
        )
    }

    fn lower_table_row(row: mir::TableRow, diagnostics: &mut Vec<Diagnostic>) -> TableRow {
        let (cells, origin) = row.into_parts();
        TableRow::from_source(
            cells
                .into_iter()
                .map(|cell| {
                    let (width, paragraph, cell_origin) = cell.into_parts();
                    TableCell::from_source(
                        Twips::from_validated(width.value()),
                        Self::lower_paragraph(paragraph, diagnostics),
                        cell_origin,
                    )
                })
                .collect(),
            origin,
        )
    }

    fn lower_paragraph(paragraph: mir::Paragraph, diagnostics: &mut Vec<Diagnostic>) -> Paragraph {
        let (mir_runs, properties, origin, syntax) = paragraph.into_parts();
        let style = properties.style().map(|style| match style {
            mir::BuiltinParagraphStyle::Heading(level) => BuiltinParagraphStyle::Heading(level),
        });
        let outline_level = properties
            .outline_level()
            .map(|level| WordOutlineLevel::from_validated(level.value()));
        let numbering = properties.numbering().map(|reference| {
            NumberingReference::new(
                NumberId::from_instance_index(reference.instance().index()),
                NumberingLevel::from_validated(reference.level().value()),
            )
        });
        let properties = ParagraphProperties::from_lowered(
            style,
            outline_level,
            numbering,
            properties.keeps_with_next(),
            properties.keeps_together(),
        );
        let mut runs = Vec::new();
        for mir_run in mir_runs {
            let (text, properties, provenance, run_origin) = mir_run.into_parts();
            match Text::new(text) {
                Ok(text) => {
                    let mut run = Run::from_source(text, run_origin);
                    if properties.is_bold() {
                        run = run.with_bold();
                    }
                    if properties.is_italic() {
                        run = run.with_italic();
                    }
                    runs.push(run);
                }
                Err(error) => {
                    let character_length = error.character().len_utf8();
                    if let Some(span) = provenance.source_span(error.byte_index(), character_length)
                    {
                        diagnostics
                            .push(Diagnostic::invalid_xml_character(error.character(), span));
                    } else {
                        diagnostics.push(Diagnostic::internal_invariant(
                            "text provenance did not cover an invalid XML character",
                            run_origin.unwrap_or(origin),
                        ));
                    }
                }
            }
        }
        if runs.is_empty() {
            runs.push(Run::from_source(Text::empty(), Some(origin)));
        }
        Paragraph::from_source(runs, properties, origin, syntax)
    }
}
