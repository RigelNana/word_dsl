use super::story::StoryLowerRefs;
use super::*;

impl MirLower {
    pub(super) fn lower_paragraph(
        paragraph: mir::Paragraph,
        refs: StoryLowerRefs<'_>,
        next_drawing_id: &mut u32,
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
        let effective_font_half_points = match style {
            Some(ParagraphStyleReference::Custom(id)) => refs
                .paragraph_style_font_sizes
                .get(id.value() as usize)
                .copied()
                .flatten()
                .or(refs.normal_font_size),
            Some(ParagraphStyleReference::Builtin(BuiltinParagraphStyle::Heading(level))) => refs
                .heading_font_sizes
                .get(usize::from(level.saturating_sub(1)))
                .copied()
                .flatten()
                .or(refs.normal_font_size),
            None => refs.normal_font_size,
        };
        let properties = ParagraphProperties::from_lowered(
            style,
            outline_level,
            numbering,
            Self::lower_paragraph_format(direct, effective_font_half_points),
        );
        let mut runs = Vec::with_capacity(mir_runs.len());
        let mut run_boundaries = Vec::with_capacity(mir_runs.len() + 1);
        for mir_run in mir_runs {
            run_boundaries.push(runs.len());
            if let Some(run) = Self::lower_run(mir_run, refs, next_drawing_id, origin, diagnostics)
            {
                runs.push(run);
            }
        }
        run_boundaries.push(runs.len());
        let mut range_markers = Vec::with_capacity(range_events.len());
        for event in range_events {
            let (run_boundary, kind, event_origin) = event.into_parts();
            let run_boundary = run_boundaries[run_boundary];
            let marker = match kind {
                mir::RangeEventKind::BookmarkStart(bookmark) => {
                    RangeMarker::bookmark_start(run_boundary, refs.bookmarks[bookmark.index()])
                }
                mir::RangeEventKind::BookmarkEnd(bookmark) => {
                    RangeMarker::bookmark_end(run_boundary, refs.bookmarks[bookmark.index()].id())
                }
                mir::RangeEventKind::CommentStart(comment) => {
                    RangeMarker::comment_start(run_boundary, refs.comments[comment.index()])
                }
                mir::RangeEventKind::CommentEnd(comment) => {
                    RangeMarker::comment_end(run_boundary, refs.comments[comment.index()])
                }
                mir::RangeEventKind::RevisionStart(revision) => RangeMarker::revision_start(
                    run_boundary,
                    refs.revisions[revision.index()].clone(),
                ),
                mir::RangeEventKind::RevisionEnd(revision) => {
                    RangeMarker::revision_end(run_boundary, refs.revisions[revision.index()].kind())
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
                mir::RangeEventKind::HyperlinkStart(hyperlink) => {
                    let (target, tooltip) = hyperlink.into_parts();
                    let target = match target {
                        mir::HyperlinkTarget::External(url) => {
                            let (text, provenance, url_origin) = url.into_parts();
                            let Some(url) = Self::lower_text(
                                text,
                                provenance,
                                url_origin,
                                event_origin,
                                diagnostics,
                            ) else {
                                continue;
                            };
                            WordHyperlinkTarget::External(url)
                        }
                        mir::HyperlinkTarget::Internal(bookmark) => {
                            WordHyperlinkTarget::Internal(refs.bookmarks[bookmark.index()].name())
                        }
                    };
                    let tooltip = match tooltip {
                        Some(tooltip) => {
                            let (text, provenance, tooltip_origin) = tooltip.into_parts();
                            Self::lower_text(
                                text,
                                provenance,
                                tooltip_origin,
                                event_origin,
                                diagnostics,
                            )
                        }
                        None => None,
                    };
                    RangeMarker::hyperlink_start(run_boundary, WordHyperlink::new(target, tooltip))
                }
                mir::RangeEventKind::HyperlinkEnd => RangeMarker::hyperlink_end(run_boundary),
            };
            range_markers.push(marker);
        }
        if runs.is_empty() {
            runs.push(Run::from_source(Text::empty(), Some(origin)));
        }
        Paragraph::from_source(runs, range_markers, properties, origin, syntax)
    }
    pub(super) fn lower_run(
        mir_run: mir::Run,
        refs: StoryLowerRefs<'_>,
        next_drawing_id: &mut u32,
        paragraph_origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Run> {
        let (content, properties, run_origin) = mir_run.into_parts();
        let (character_style, direct) = properties.into_parts();
        let direct = Self::lower_character_style_properties(
            direct,
            run_origin.unwrap_or(paragraph_origin),
            diagnostics,
        )?;
        let character_style =
            character_style.map(|style| WordCharacterStyleId::from_validated(style.value()));
        let run = match content {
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
                            Self::lower_run(run, refs, next_drawing_id, field_origin, diagnostics)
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
                    mir::FieldInstruction::Reference {
                        bookmark,
                        mode,
                        suppress_non_delimiters,
                        hyperlink,
                    } => WordField::reference(
                        refs.bookmarks[bookmark.index()].name(),
                        match mode {
                            mir::WordReferenceMode::Text => WordReferenceMode::Text,
                            mir::WordReferenceMode::Number => WordReferenceMode::Number,
                            mir::WordReferenceMode::NumberNoContext => {
                                WordReferenceMode::NumberNoContext
                            }
                            mir::WordReferenceMode::NumberFull => WordReferenceMode::NumberFull,
                        },
                        suppress_non_delimiters,
                        hyperlink,
                        cached_result,
                        dirty,
                        locked,
                        representation,
                        field_origin,
                    ),
                    mir::FieldInstruction::PageReference(bookmark) => WordField::page_reference(
                        refs.bookmarks[bookmark.index()].name(),
                        cached_result,
                        dirty,
                        locked,
                        representation,
                        field_origin,
                    ),
                    mir::FieldInstruction::StyleReference {
                        target,
                        include_number,
                    } => {
                        let (argument, quoted) = match target {
                            mir::WordStyleRefTarget::Normal => ("Normal".to_owned(), true),
                            mir::WordStyleRefTarget::Heading(level) => (level.to_string(), false),
                            mir::WordStyleRefTarget::Custom(id) => (
                                refs.paragraph_style_names[id.value() as usize].clone(),
                                true,
                            ),
                        };
                        WordField::style_reference(
                            &argument,
                            quoted,
                            include_number,
                            cached_result,
                            dirty,
                            locked,
                            representation,
                            field_origin,
                        )
                    }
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
                    mir::FieldInstruction::ListOfCaptions {
                        sequence,
                        include_page_numbers,
                        hyperlinks,
                    } => WordField::list_of_captions(
                        &sequence,
                        include_page_numbers,
                        hyperlinks,
                        cached_result,
                        dirty,
                        locked,
                        representation,
                        field_origin,
                    ),
                    mir::FieldInstruction::Seq {
                        identifier,
                        format,
                        reset_at_heading,
                        restart,
                    } => {
                        let format = match format {
                            mir::WordSeqFormat::Arabic => WordSeqFormat::Arabic,
                            mir::WordSeqFormat::UpperRoman => WordSeqFormat::UpperRoman,
                            mir::WordSeqFormat::LowerRoman => WordSeqFormat::LowerRoman,
                            mir::WordSeqFormat::UpperLetter => WordSeqFormat::UpperLetter,
                            mir::WordSeqFormat::LowerLetter => WordSeqFormat::LowerLetter,
                        };
                        WordField::seq(
                            &identifier,
                            format,
                            reset_at_heading,
                            restart,
                            cached_result,
                            dirty,
                            locked,
                            representation,
                            field_origin,
                        )
                    }
                    mir::FieldInstruction::StyleReferenceChapter { level } => {
                        WordField::style_reference_chapter(
                            level,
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
                Run::from_note_reference(refs.note_references[reference.note().index()], run_origin)
            }
            mir::RunContent::Break(kind) => {
                let kind = match kind {
                    mir::WordBreakKind::TextWrapping { clear } => {
                        WordBreak::TextWrapping(clear.map(|value| match value {
                            mir::WordBreakClear::None => WordBreakClear::None,
                            mir::WordBreakClear::Left => WordBreakClear::Left,
                            mir::WordBreakClear::Right => WordBreakClear::Right,
                            mir::WordBreakClear::All => WordBreakClear::All,
                        }))
                    }
                    mir::WordBreakKind::Page => WordBreak::Page,
                    mir::WordBreakKind::Column => WordBreak::Column,
                };
                Run::from_break(kind, run_origin)
            }
            mir::RunContent::Tab => Run::from_tab(run_origin),
            mir::RunContent::Symbol(symbol) => {
                let (font, char_code) = symbol.into_parts();
                let (font_text, provenance, font_origin) = font.into_parts();
                let font = Self::lower_text(
                    font_text,
                    provenance,
                    font_origin,
                    run_origin.unwrap_or(paragraph_origin),
                    diagnostics,
                )?;
                Run::from_symbol(WordSymbol::new(font, char_code), run_origin)
            }
            mir::RunContent::Drawing(drawing) => {
                let image = Self::lower_inline_drawing(drawing, *next_drawing_id, diagnostics)?;
                *next_drawing_id = next_drawing_id
                    .checked_add(1)
                    .expect("a Vec cannot contain more than u32::MAX drawings");
                Run::from_drawing(image, run_origin)
            }
            mir::RunContent::Math(math) => {
                let math = Self::lower_mir_math(
                    math,
                    run_origin.unwrap_or(paragraph_origin),
                    diagnostics,
                )?;
                Run::from_math(math, run_origin)
            }
        };
        Some(run.with_formatting(character_style, direct))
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
