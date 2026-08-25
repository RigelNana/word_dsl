use super::*;

impl MirLower {
    pub(super) fn lower_paragraph(
        paragraph: mir::Paragraph,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Paragraph {
        let (mir_runs, properties, origin, syntax) = paragraph.into_parts();
        let style = properties.style().map(|style| match style {
            mir::ParagraphStyleReference::Builtin(mir::BuiltinParagraphStyle::Heading(level)) => {
                ParagraphStyleReference::Builtin(BuiltinParagraphStyle::Heading(level))
            }
            mir::ParagraphStyleReference::Custom(id) => {
                ParagraphStyleReference::Custom(WordParagraphStyleId::from_validated(id.value()))
            }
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
    pub(super) fn lower_run(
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
        if properties.is_underlined() {
            run = run.with_underline();
        }
        match properties.baseline() {
            Some(mir::WordBaselinePosition::Superscript) => {
                run = run.with_superscript();
            }
            Some(mir::WordBaselinePosition::Subscript) => {
                run = run.with_subscript();
            }
            Some(mir::WordBaselinePosition::Normal) | None => {}
        }
        if properties.is_strikethrough() {
            run = run.with_strikethrough();
        }
        Some(run)
    }
    pub(super) fn lower_text(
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
