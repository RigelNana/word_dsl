use super::*;

impl MirLower {
    pub(super) fn lower_paragraph(
        paragraph: mir::Paragraph,
        note_references: &[NoteReference],
        bookmarks: &[WordBookmark],
        comments: &[WordCommentId],
        revisions: &[WordRevision],
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Paragraph {
        let (mir_runs, range_events, properties, origin, syntax) = paragraph.into_parts();
        let (style, outline_level, numbering, direct) = properties.into_parts();
        let style = style.map(|style| match style {
            mir::ParagraphStyleReference::Builtin(mir::BuiltinParagraphStyle::Heading(level)) => {
                ParagraphStyleReference::Builtin(BuiltinParagraphStyle::Heading(level))
            }
            mir::ParagraphStyleReference::Custom(id) => {
                ParagraphStyleReference::Custom(WordParagraphStyleId::from_validated(id.value()))
            }
        });
        let outline_level =
            outline_level.map(|level| WordOutlineLevel::from_validated(level.value()));
        let numbering = numbering.map(|reference| {
            NumberingReference::new(
                NumberId::from_instance_index(reference.instance().index()),
                NumberingLevel::from_validated(reference.level().value()),
            )
        });
        let properties = ParagraphProperties::from_lowered(
            style,
            outline_level,
            numbering,
            Self::lower_paragraph_format(direct),
        );
        let mut runs = Vec::with_capacity(mir_runs.len());
        let mut run_boundaries = Vec::with_capacity(mir_runs.len() + 1);
        for mir_run in mir_runs {
            run_boundaries.push(runs.len());
            if let Some(run) =
                Self::lower_run(mir_run, note_references, bookmarks, origin, diagnostics)
            {
                runs.push(run);
            }
        }
        run_boundaries.push(runs.len());
        let range_markers = range_events
            .into_iter()
            .map(|event| {
                let (run_boundary, kind, _) = event.into_parts();
                let run_boundary = run_boundaries[run_boundary];
                match kind {
                    mir::RangeEventKind::BookmarkStart(bookmark) => {
                        RangeMarker::bookmark_start(run_boundary, bookmarks[bookmark.index()])
                    }
                    mir::RangeEventKind::BookmarkEnd(bookmark) => {
                        RangeMarker::bookmark_end(run_boundary, bookmarks[bookmark.index()].id())
                    }
                    mir::RangeEventKind::CommentStart(comment) => {
                        RangeMarker::comment_start(run_boundary, comments[comment.index()])
                    }
                    mir::RangeEventKind::CommentEnd(comment) => {
                        RangeMarker::comment_end(run_boundary, comments[comment.index()])
                    }
                    mir::RangeEventKind::RevisionStart(revision) => RangeMarker::revision_start(
                        run_boundary,
                        revisions[revision.index()].clone(),
                    ),
                    mir::RangeEventKind::RevisionEnd(revision) => {
                        RangeMarker::revision_end(run_boundary, revisions[revision.index()].kind())
                    }
                    mir::RangeEventKind::ContentControlStart(properties) => {
                        RangeMarker::content_control_start(
                            run_boundary,
                            Self::lower_content_control_properties(*properties),
                        )
                    }
                    mir::RangeEventKind::ContentControlEnd(_) => {
                        RangeMarker::content_control_end(run_boundary)
                    }
                }
            })
            .collect();
        if runs.is_empty() {
            runs.push(Run::from_source(Text::empty(), Some(origin)));
        }
        Paragraph::from_source(runs, range_markers, properties, origin, syntax)
    }
    pub(super) fn lower_run(
        mir_run: mir::Run,
        note_references: &[NoteReference],
        bookmarks: &[WordBookmark],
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
                        .filter_map(|run| {
                            Self::lower_run(
                                run,
                                note_references,
                                bookmarks,
                                field_origin,
                                diagnostics,
                            )
                        })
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
                    mir::FieldInstruction::Reference(bookmark) => WordField::reference(
                        bookmarks[bookmark.index()].name(),
                        cached_result,
                        dirty,
                        locked,
                        representation,
                        field_origin,
                    ),
                    mir::FieldInstruction::PageReference(bookmark) => WordField::page_reference(
                        bookmarks[bookmark.index()].name(),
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
            mir::RunContent::NoteReference(reference) => {
                Run::from_note_reference(note_references[reference.note().index()], run_origin)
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
        if let Some(style) = properties.character_style() {
            run = run.with_character_style(WordCharacterStyleId::from_validated(style.value()));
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
