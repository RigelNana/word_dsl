use super::*;

struct InlineRunBuilder {
    runs: Vec<Run>,
    range_events: Vec<RangeEvent>,
    merge_allowed: bool,
}

impl InlineRunBuilder {
    const fn new() -> Self {
        Self {
            runs: Vec::new(),
            range_events: Vec::new(),
            merge_allowed: true,
        }
    }

    fn push_text(&mut self, run: Run) {
        if self.merge_allowed {
            let properties = run.properties();
            if let Some(previous) = self
                .runs
                .last_mut()
                .filter(|previous| previous.is_text() && previous.properties() == properties)
            {
                previous.append(run);
                return;
            }
        }
        self.runs.push(run);
        self.merge_allowed = true;
    }

    fn push_atomic(&mut self, run: Run) {
        self.runs.push(run);
        self.merge_allowed = true;
    }

    /// Forbids merging the next text run with the previous one, forming a
    /// run boundary at a span edge.
    fn prevent_merge(&mut self) {
        self.merge_allowed = false;
    }

    fn bookmark_start(&mut self, bookmark: MirBookmarkId, origin: SourceSpan) {
        self.range_events.push(RangeEvent::bookmark_start(
            self.runs.len(),
            bookmark,
            origin,
        ));
        self.merge_allowed = false;
    }

    fn bookmark_end(&mut self, bookmark: MirBookmarkId, origin: SourceSpan) {
        self.range_events
            .push(RangeEvent::bookmark_end(self.runs.len(), bookmark, origin));
        self.merge_allowed = false;
    }
    fn comment_start(&mut self, comment: MirCommentId, origin: SourceSpan) {
        self.range_events
            .push(RangeEvent::comment_start(self.runs.len(), comment, origin));
        self.merge_allowed = false;
    }

    fn comment_end(&mut self, comment: MirCommentId, origin: SourceSpan) {
        self.range_events
            .push(RangeEvent::comment_end(self.runs.len(), comment, origin));
        self.merge_allowed = false;
    }
    fn revision_start(&mut self, revision: MirRevisionId, origin: SourceSpan) {
        self.range_events.push(RangeEvent::revision_start(
            self.runs.len(),
            revision,
            origin,
        ));
        self.merge_allowed = false;
    }

    fn revision_end(&mut self, revision: MirRevisionId, origin: SourceSpan) {
        self.range_events
            .push(RangeEvent::revision_end(self.runs.len(), revision, origin));
        self.merge_allowed = false;
    }
    fn content_control_start(
        &mut self,
        properties: WordContentControlProperties,
        origin: SourceSpan,
    ) {
        self.range_events.push(RangeEvent::content_control_start(
            self.runs.len(),
            properties,
            origin,
        ));
        self.merge_allowed = false;
    }

    fn content_control_end(&mut self, id: WordContentControlId, origin: SourceSpan) {
        self.range_events
            .push(RangeEvent::content_control_end(self.runs.len(), id, origin));
        self.merge_allowed = false;
    }

    fn hyperlink_start(&mut self, hyperlink: WordHyperlink, origin: SourceSpan) {
        self.range_events.push(RangeEvent::hyperlink_start(
            self.runs.len(),
            hyperlink,
            origin,
        ));
        self.merge_allowed = false;
    }

    fn hyperlink_end(&mut self, origin: SourceSpan) {
        self.range_events
            .push(RangeEvent::hyperlink_end(self.runs.len(), origin));
        self.merge_allowed = false;
    }

    fn into_parts(self) -> (Vec<Run>, Vec<RangeEvent>) {
        (self.runs, self.range_events)
    }
}

impl HirLower {
    pub(super) fn lower_paragraph(
        content: hir::InlineSequence,
        properties: ParagraphProperties,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
        context: &mut FlowLowerContext<'_>,
    ) -> Paragraph {
        let mut builder = InlineRunBuilder::new();
        Self::lower_inline_sequence(
            content,
            &RunProperties::default(),
            None,
            &mut builder,
            context,
        );
        let (runs, range_events) = builder.into_parts();
        Paragraph::new(runs, range_events, properties, origin, syntax)
    }

    pub(super) fn lower_math_number_sequence(
        content: hir::InlineSequence,
        context: &mut FlowLowerContext<'_>,
    ) -> (Vec<Run>, Vec<RangeEvent>) {
        let mut builder = InlineRunBuilder::new();
        Self::lower_inline_sequence(
            content,
            &RunProperties::default(),
            None,
            &mut builder,
            context,
        );
        builder.into_parts()
    }

    fn lower_inline_sequence(
        sequence: hir::InlineSequence,
        properties: &RunProperties,
        style_origin: Option<SourceSpan>,
        builder: &mut InlineRunBuilder,
        context: &mut FlowLowerContext<'_>,
    ) {
        for inline in sequence.into_items() {
            match inline {
                hir::Inline::Text(fragment) => {
                    let (text, provenance, text_origin) = fragment.into_parts();
                    if text.is_empty() {
                        continue;
                    }
                    let origin = Self::cover_origins(text_origin, style_origin);
                    builder.push_text(Run::new(text, properties.clone(), provenance, origin));
                }
                hir::Inline::Strong { content, origin } => {
                    let nested = properties.clone().with_bold();
                    Self::lower_inline_sequence(
                        content,
                        &nested,
                        Self::cover_origins(style_origin, Some(origin)),
                        builder,
                        context,
                    );
                }
                hir::Inline::Emphasis { content, origin } => {
                    let nested = properties.clone().with_italic();
                    Self::lower_inline_sequence(
                        content,
                        &nested,
                        Self::cover_origins(style_origin, Some(origin)),
                        builder,
                        context,
                    );
                }
                hir::Inline::Underline { content, origin } => {
                    let nested = properties.clone().with_underline();
                    Self::lower_inline_sequence(
                        content,
                        &nested,
                        Self::cover_origins(style_origin, Some(origin)),
                        builder,
                        context,
                    );
                }
                hir::Inline::Superscript { content, origin } => {
                    let nested = properties.clone().with_superscript();
                    Self::lower_inline_sequence(
                        content,
                        &nested,
                        Self::cover_origins(style_origin, Some(origin)),
                        builder,
                        context,
                    );
                }
                hir::Inline::Subscript { content, origin } => {
                    let nested = properties.clone().with_subscript();
                    Self::lower_inline_sequence(
                        content,
                        &nested,
                        Self::cover_origins(style_origin, Some(origin)),
                        builder,
                        context,
                    );
                }
                hir::Inline::Strikethrough { content, origin } => {
                    let nested = properties.clone().with_strikethrough();
                    Self::lower_inline_sequence(
                        content,
                        &nested,
                        Self::cover_origins(style_origin, Some(origin)),
                        builder,
                        context,
                    );
                }
                hir::Inline::Span {
                    style,
                    properties: direct,
                    content,
                    origin,
                } => {
                    let style =
                        style.map(|style| WordCharacterStyleId::from_validated(style.value()));
                    let mut direct = Self::lower_character_style_properties(direct);
                    if direct.assign_fit_text_id(*context.next_fit_text_id) {
                        *context.next_fit_text_id = context
                            .next_fit_text_id
                            .checked_add(1)
                            .expect("a document cannot contain more than u32::MAX fit_width spans");
                    }
                    let nested = properties.clone().with_span_format(style, direct);
                    builder.prevent_merge();
                    Self::lower_inline_sequence(
                        content,
                        &nested,
                        Self::cover_origins(style_origin, Some(origin)),
                        builder,
                        context,
                    );
                    builder.prevent_merge();
                }
                hir::Inline::Bookmark(bookmark) => {
                    let (bookmark, content, origin) = bookmark.into_parts();
                    let bookmark = MirBookmarkId::from_index(bookmark.index());
                    builder.bookmark_start(bookmark, origin);
                    Self::lower_inline_sequence(
                        content,
                        properties,
                        style_origin,
                        builder,
                        context,
                    );
                    builder.bookmark_end(bookmark, origin);
                }
                hir::Inline::Comment(comment) => {
                    let (comment, content, origin) = comment.into_parts();
                    let comment = MirCommentId::from_index(comment.index());
                    builder.comment_start(comment, origin);
                    Self::lower_inline_sequence(
                        content,
                        properties,
                        style_origin,
                        builder,
                        context,
                    );
                    builder.comment_end(comment, origin);
                }
                hir::Inline::Revision(revision) => {
                    let (revision, content, origin) = revision.into_parts();
                    let revision = MirRevisionId::from_index(revision.index());
                    builder.revision_start(revision, origin);
                    Self::lower_inline_sequence(
                        content,
                        properties,
                        style_origin,
                        builder,
                        context,
                    );
                    builder.revision_end(revision, origin);
                }
                hir::Inline::ContentControl(content_control) => {
                    let (control_properties, content, origin) = content_control.into_parts();
                    let plan = Self::lower_content_control_properties(control_properties);
                    let id = plan.id();
                    builder.content_control_start(plan, origin);
                    Self::lower_inline_sequence(
                        content,
                        properties,
                        style_origin,
                        builder,
                        context,
                    );
                    builder.content_control_end(id, origin);
                }
                hir::Inline::Field(field) => {
                    let (kind, field_origin) = field.into_parts();
                    let plan = match kind {
                        hir::InlineFieldKind::PageNumber => {
                            WordFieldPlan::page_number(field_origin)
                        }
                        hir::InlineFieldKind::PageCount => WordFieldPlan::page_count(field_origin),
                        hir::InlineFieldKind::Reference {
                            target: bookmark,
                            mode,
                            suppress_non_delimiters,
                            hyperlink,
                            cached_result,
                        } => {
                            let bookmark = MirBookmarkId::from_index(bookmark.index());
                            let mode = match mode {
                                hir::ReferenceMode::Text => WordReferenceMode::Text,
                                hir::ReferenceMode::Number => WordReferenceMode::Number,
                                hir::ReferenceMode::NumberNoContext => {
                                    WordReferenceMode::NumberNoContext
                                }
                                hir::ReferenceMode::NumberFull => WordReferenceMode::NumberFull,
                            };
                            if let Some(cached) = cached_result {
                                let run = Run::new(
                                    cached,
                                    properties.clone(),
                                    crate::source::TextProvenance::new(),
                                    Some(field_origin),
                                );
                                WordFieldPlan::reference_with_cached(
                                    bookmark,
                                    mode,
                                    suppress_non_delimiters,
                                    hyperlink,
                                    vec![run],
                                    field_origin,
                                )
                            } else {
                                WordFieldPlan::reference(
                                    bookmark,
                                    mode,
                                    suppress_non_delimiters,
                                    hyperlink,
                                    field_origin,
                                )
                            }
                        }
                        hir::InlineFieldKind::PageReference(bookmark) => {
                            WordFieldPlan::page_reference(
                                MirBookmarkId::from_index(bookmark.index()),
                                field_origin,
                            )
                        }
                        hir::InlineFieldKind::StyleReference {
                            target,
                            include_number,
                        } => {
                            let target = match target {
                                hir::StyleRefTarget::Normal => WordStyleRefTarget::Normal,
                                hir::StyleRefTarget::Heading(level) => {
                                    *context.includes_headings = true;
                                    WordStyleRefTarget::Heading(level)
                                }
                                hir::StyleRefTarget::Custom(id) => {
                                    WordStyleRefTarget::Custom(Self::lower_style_id(id))
                                }
                            };
                            WordFieldPlan::style_reference(target, include_number, field_origin)
                        }
                        hir::InlineFieldKind::StyleReferenceChapter {
                            level,
                            cached_result,
                        } => {
                            *context.includes_headings = true;
                            let cached_runs = cached_result.map(|cached| {
                                vec![Run::new(
                                    cached,
                                    properties.clone(),
                                    crate::source::TextProvenance::new(),
                                    Some(field_origin),
                                )]
                            });
                            WordFieldPlan::style_reference_chapter(level, cached_runs, field_origin)
                        }
                        hir::InlineFieldKind::Seq {
                            identifier,
                            format,
                            reset_at_heading,
                            restart,
                            cached_result,
                        } => {
                            let format = match format {
                                hir::SeqNumberFormat::Arabic => WordSeqFormat::Arabic,
                                hir::SeqNumberFormat::UpperRoman => WordSeqFormat::UpperRoman,
                                hir::SeqNumberFormat::LowerRoman => WordSeqFormat::LowerRoman,
                                hir::SeqNumberFormat::UpperLetter => WordSeqFormat::UpperLetter,
                                hir::SeqNumberFormat::LowerLetter => WordSeqFormat::LowerLetter,
                            };
                            let cached_runs = cached_result.map(|cached| {
                                vec![Run::new(
                                    cached,
                                    properties.clone(),
                                    crate::source::TextProvenance::new(),
                                    Some(field_origin),
                                )]
                            });
                            WordFieldPlan::seq(
                                identifier,
                                format,
                                reset_at_heading,
                                restart,
                                cached_runs,
                                field_origin,
                            )
                        }
                    };
                    builder.push_atomic(Run::field(
                        plan,
                        properties.clone(),
                        Self::cover_origins(Some(field_origin), style_origin),
                    ));
                }
                hir::Inline::NoteReference(reference) => {
                    let reference_origin = reference.origin();
                    builder.push_atomic(Run::note_reference(
                        NoteReference::new(MirNoteId::from_index(reference.note().index())),
                        properties.clone(),
                        Self::cover_origins(Some(reference_origin), style_origin),
                    ));
                }
                hir::Inline::Break { kind, origin } => {
                    let word_break = match kind {
                        hir::InlineBreakKind::Line { clear } => WordBreakKind::TextWrapping {
                            clear: clear.map(|value| match value {
                                hir::BreakClear::None => WordBreakClear::None,
                                hir::BreakClear::Left => WordBreakClear::Left,
                                hir::BreakClear::Right => WordBreakClear::Right,
                                hir::BreakClear::All => WordBreakClear::All,
                            }),
                        },
                        hir::InlineBreakKind::Page => WordBreakKind::Page,
                        hir::InlineBreakKind::Column => WordBreakKind::Column,
                    };
                    builder.push_atomic(Run::break_run(
                        word_break,
                        properties.clone(),
                        Self::cover_origins(Some(origin), style_origin),
                    ));
                }
                hir::Inline::Tab { origin } => {
                    builder.push_atomic(Run::tab(
                        properties.clone(),
                        Self::cover_origins(Some(origin), style_origin),
                    ));
                }
                hir::Inline::Symbol(symbol) => {
                    let (font, char_code, origin) = symbol.into_parts();
                    let (text, provenance, font_origin) = font.into_parts();
                    builder.push_atomic(Run::symbol(
                        WordSymbol::new(
                            PropertyText::new(text, provenance, font_origin),
                            char_code,
                        ),
                        properties.clone(),
                        Self::cover_origins(Some(origin), style_origin),
                    ));
                }
                hir::Inline::Link(link) => {
                    let (target, tooltip, content, origin) = link.into_parts();
                    let target = match target {
                        hir::LinkTarget::External(fragment) => {
                            let (text, provenance, origin) = fragment.into_parts();
                            HyperlinkTarget::External(PropertyText::new(text, provenance, origin))
                        }
                        hir::LinkTarget::Internal(bookmark) => {
                            HyperlinkTarget::Internal(MirBookmarkId::from_index(bookmark.index()))
                        }
                    };
                    let tooltip = tooltip.map(|fragment| {
                        let (text, provenance, origin) = fragment.into_parts();
                        PropertyText::new(text, provenance, origin)
                    });
                    builder.hyperlink_start(WordHyperlink::new(target, tooltip), origin);
                    Self::lower_inline_sequence(
                        content,
                        properties,
                        style_origin,
                        builder,
                        context,
                    );
                    builder.hyperlink_end(origin);
                }
                hir::Inline::Image(figure) => {
                    let (asset, size, alt_text, image_origin) = figure.into_parts();
                    let Some((resource, pixels)) = context
                        .resource_by_asset
                        .get(asset.index())
                        .copied()
                        .flatten()
                    else {
                        continue;
                    };
                    let Some(extent) =
                        Self::resolve_image_extent(size, pixels, image_origin, context.diagnostics)
                    else {
                        continue;
                    };
                    let (text, provenance, text_origin) = alt_text.into_parts();
                    builder.push_atomic(Run::drawing(
                        InlineDrawing::new(
                            resource,
                            extent,
                            AlternativeText::new(text, provenance, text_origin),
                            image_origin,
                        ),
                        properties.clone(),
                        Self::cover_origins(Some(image_origin), style_origin),
                    ));
                }
                hir::Inline::Math(math) => {
                    let (expression, display, font_size, color, math_origin) = math.into_parts();
                    *context.has_math = true;
                    builder.push_atomic(Run::math(
                        MirMath::new(
                            expression,
                            display,
                            false,
                            crate::math::MathAlignment::Center,
                            font_size.map(|s| WordFontSize::from_validated(s.half_points())),
                            color.map(|c| WordColor::from_validated(c.value())),
                        ),
                        properties.clone(),
                        Self::cover_origins(Some(math_origin), style_origin),
                    ));
                }
            }
        }
    }

    pub(super) fn cover_origins(
        left: Option<SourceSpan>,
        right: Option<SourceSpan>,
    ) -> Option<SourceSpan> {
        match (left, right) {
            (Some(left), Some(right)) => Some(left.cover(right)),
            (Some(origin), None) | (None, Some(origin)) => Some(origin),
            (None, None) => None,
        }
    }
}
