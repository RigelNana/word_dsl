use crate::diagnostic::Diagnostic;
use crate::lir::{
    AbstractNumberId, AbstractNumbering, BuiltinParagraphStyle, CoreProperties, DocumentBlock, Emu,
    EmuSize, FieldRepresentation, ImageFormat, ImageHandle, InlineImage,
    LanguageTag as LirLanguageTag, NumberId, NumberingInstance, NumberingKind, NumberingLevel,
    NumberingReference, PackagePlan, PageMargins, PageProperties, PageSize, Paragraph,
    ParagraphProperties, Run, SectionBreakKind as LirSectionBreakKind, SectionColumns,
    SectionProperties, SourcePackageParts, Table, TableCell, TableGrid, TableRow, Text, Twips,
    WordDocument, WordField, WordImage, WordNumbering, WordOutlineLevel, WordSettings, WordStyles,
};
use crate::mir;
use crate::source::{SourceSpan, TextProvenance};

pub(crate) struct MirLower {
    document: mir::Document,
}

impl MirLower {
    pub(crate) const fn new(document: mir::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Result<PackagePlan, Vec<Diagnostic>> {
        let (
            sections,
            core_properties,
            style_catalog,
            numbering_catalog,
            image_catalog,
            document_origin,
            document_syntax,
        ) = self.document.into_parts();
        let mut diagnostics = Vec::new();
        let core_properties = core_properties
            .and_then(|properties| Self::lower_core_properties(properties, &mut diagnostics));
        let section_count = sections.len();
        let mut blocks = Vec::new();
        let mut final_section = None;
        let mut next_drawing_id = 1_u32;

        for (section_index, section) in sections.into_iter().enumerate() {
            let is_final = section_index + 1 == section_count;
            let (story, properties, _section_origin) = section.into_parts();
            let mut section_blocks = Vec::new();
            for block in story.into_blocks() {
                match block {
                    mir::Block::Paragraph(paragraph) => {
                        section_blocks.push(DocumentBlock::Paragraph(Self::lower_paragraph(
                            paragraph,
                            &mut diagnostics,
                        )));
                    }
                    mir::Block::Table(table) => {
                        section_blocks.push(DocumentBlock::Table(Self::lower_table(
                            table,
                            &mut diagnostics,
                        )));
                    }
                    mir::Block::Drawing(drawing) => {
                        if let Some(image) =
                            Self::lower_inline_image(drawing, next_drawing_id, &mut diagnostics)
                        {
                            section_blocks.push(DocumentBlock::InlineImage(image));
                            next_drawing_id = next_drawing_id
                                .checked_add(1)
                                .expect("a Vec cannot contain more than u32::MAX drawings");
                        }
                    }
                }
            }
            if let Some(properties) = properties {
                let properties = Self::lower_section_properties(properties, !is_final);
                if is_final {
                    final_section = Some(properties);
                } else {
                    match section_blocks.pop() {
                        Some(DocumentBlock::Paragraph(paragraph)) => {
                            section_blocks.push(DocumentBlock::Paragraph(
                                paragraph.with_section_properties(properties),
                            ));
                        }
                        Some(block) => {
                            section_blocks.push(block);
                            section_blocks.push(DocumentBlock::Paragraph(
                                Paragraph::generated_section_boundary(properties),
                            ));
                        }
                        None => section_blocks.push(DocumentBlock::Paragraph(
                            Paragraph::generated_section_boundary(properties),
                        )),
                    }
                }
            }
            blocks.extend(section_blocks);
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
        let images = image_catalog
            .into_resources()
            .into_iter()
            .map(|image| {
                let (format, bytes, _origin) = image.into_parts();
                let format = match format {
                    mir::ImageFormat::Png => ImageFormat::Png,
                    mir::ImageFormat::Jpeg => ImageFormat::Jpeg,
                };
                WordImage::new(format, bytes)
            })
            .collect();
        if diagnostics.is_empty() {
            let document = WordDocument::from_blocks(blocks, final_section);
            let settings = document
                .requires_field_update()
                .then_some(WordSettings::update_fields_on_open());
            Ok(PackagePlan::from_source(
                SourcePackageParts {
                    document,
                    styles: style_catalog
                        .includes_headings()
                        .then_some(WordStyles::with_headings()),
                    numbering,
                    settings,
                    core_properties,
                    images,
                },
                document_origin,
                document_syntax,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_section_properties(
        properties: mir::SectionPropertiesPlan,
        include_break: bool,
    ) -> SectionProperties {
        let (page, columns, break_kind) = properties.into_parts();
        let page = page.map(|page| {
            let (size, margins) = page.into_parts();
            let (width, height) = size.into_parts();
            let (top, right, bottom, left, header, footer, gutter) = margins.into_parts();
            PageProperties::new(
                PageSize::new(
                    Twips::from_validated(width.value()),
                    Twips::from_validated(height.value()),
                ),
                PageMargins::new(
                    Twips::from_validated(top.value()),
                    Twips::from_validated(right.value()),
                    Twips::from_validated(bottom.value()),
                    Twips::from_validated(left.value()),
                    Twips::from_validated(header.value()),
                    Twips::from_validated(footer.value()),
                    Twips::from_validated(gutter.value()),
                ),
            )
        });
        let columns = columns.map(|columns| SectionColumns::from_validated(columns.count()));
        let break_kind = include_break.then_some(match break_kind {
            mir::SectionBreakKind::NextPage => LirSectionBreakKind::NextPage,
        });
        SectionProperties::new(page, columns, break_kind)
    }

    fn lower_core_properties(
        properties: mir::CorePropertiesPlan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<CoreProperties> {
        let (title, authors, language, origin) = properties.into_parts();
        let title = title.and_then(|value| Self::lower_property_text(value, origin, diagnostics));
        let authors = authors
            .into_iter()
            .filter_map(|value| Self::lower_property_text(value, origin, diagnostics))
            .collect();
        let language = language.and_then(|language| {
            Self::lower_property_text(language.into_value(), origin, diagnostics)
                .map(LirLanguageTag::from_validated)
        });
        Some(CoreProperties::new(title, authors, language))
    }

    fn lower_property_text(
        value: mir::PropertyText,
        fallback_origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Text> {
        let (text, provenance, origin) = value.into_parts();
        Self::lower_text(text, provenance, origin, fallback_origin, diagnostics)
    }

    fn lower_inline_image(
        drawing: mir::DrawingParagraph,
        document_property_id: u32,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<InlineImage> {
        let (resource, extent, alt_text, origin) = drawing.into_parts();
        let (width, height) = extent.into_parts();
        let (alt_text, provenance, text_origin) = alt_text.into_parts();
        let alt_text = Self::lower_text(alt_text, provenance, text_origin, origin, diagnostics)?;
        Some(InlineImage::from_source(
            ImageHandle::from_index(resource.index()),
            EmuSize::from_validated(
                Emu::from_validated(width.value()),
                Emu::from_validated(height.value()),
            ),
            alt_text,
            document_property_id,
            origin,
        ))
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
        let mut runs: Vec<_> = mir_runs
            .into_iter()
            .filter_map(|run| Self::lower_run(run, origin, diagnostics))
            .collect();
        if runs.is_empty() {
            runs.push(Run::from_source(Text::empty(), Some(origin)));
        }
        Paragraph::from_source(runs, properties, origin, syntax)
    }
    fn lower_run(
        mir_run: mir::Run,
        paragraph_origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Run> {
        let (content, properties, run_origin) = mir_run.into_parts();
        let mut run = match content {
            mir::RunContent::Text { text, provenance } => {
                let text =
                    Self::lower_text(text, provenance, run_origin, paragraph_origin, diagnostics)?;
                Run::from_source(text, run_origin)
            }
            mir::RunContent::Field(field) => {
                let (instruction, cached_result, dirty, locked, representation, field_origin) =
                    field.into_parts();
                let cached_result = cached_result.map(|runs| {
                    runs.into_iter()
                        .filter_map(|run| Self::lower_run(run, field_origin, diagnostics))
                        .collect()
                });
                let representation = match representation {
                    mir::FieldRepresentation::Simple => FieldRepresentation::Simple,
                    mir::FieldRepresentation::Complex => FieldRepresentation::Complex,
                };
                let field = match instruction {
                    mir::FieldInstruction::PageNumber => WordField::page_number(
                        cached_result,
                        dirty,
                        locked,
                        representation,
                        field_origin,
                    ),
                    mir::FieldInstruction::PageCount => WordField::page_count(
                        cached_result,
                        dirty,
                        locked,
                        representation,
                        field_origin,
                    ),
                    mir::FieldInstruction::TableOfContents(options) => {
                        let (level_start, level_end, include_page_numbers, hyperlinks) =
                            options.into_parts();
                        WordField::table_of_contents(
                            level_start,
                            level_end,
                            include_page_numbers,
                            hyperlinks,
                            cached_result,
                            dirty,
                            locked,
                            representation,
                            field_origin,
                        )
                    }
                };
                Run::from_field(field, run_origin)
            }
        };
        if properties.is_bold() {
            run = run.with_bold();
        }
        if properties.is_italic() {
            run = run.with_italic();
        }
        Some(run)
    }

    fn lower_text(
        value: String,
        provenance: TextProvenance,
        value_origin: Option<SourceSpan>,
        fallback_origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Text> {
        match Text::new(value) {
            Ok(text) => Some(text),
            Err(error) => {
                let character_length = error.character().len_utf8();
                if let Some(span) = provenance.source_span(error.byte_index(), character_length) {
                    diagnostics.push(Diagnostic::invalid_xml_character(error.character(), span));
                } else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "text provenance did not cover an invalid XML character",
                        value_origin.unwrap_or(fallback_origin),
                    ));
                }
                None
            }
        }
    }
}
