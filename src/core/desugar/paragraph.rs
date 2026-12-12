use super::*;
mod tabs;

#[derive(Clone, Copy)]
pub(crate) enum DiagnosticReporter {
    Paragraph,
    Style,
    TableStyle,
    Table,
    Math,
    Caption,
    Bibliography,
}

impl DiagnosticReporter {
    pub(super) fn invalid(self, name: &str, expected: &str, span: SourceSpan) -> Diagnostic {
        match self {
            Self::Paragraph => Diagnostic::invalid_paragraph_argument(name, expected, span),
            Self::Style | Self::TableStyle => {
                Diagnostic::invalid_style_property(name, expected, span)
            }
            Self::Table => Diagnostic::invalid_table_argument(name, expected, span),
            Self::Math => Diagnostic::invalid_math_argument(name, expected, span),
            Self::Caption => Diagnostic::invalid_caption_argument(name, expected, span),
            Self::Bibliography => Diagnostic::invalid_bibliography_property(name, expected, span),
        }
    }

    pub(super) fn duplicate(self, name: &str, span: SourceSpan) -> Diagnostic {
        match self {
            Self::Paragraph => Diagnostic::duplicate_paragraph_argument(name, span),
            Self::Style | Self::TableStyle => Diagnostic::duplicate_style_property(name, span),
            Self::Table => Diagnostic::duplicate_table_argument(name, span),
            Self::Math => Diagnostic::duplicate_math_argument(name, span),
            Self::Caption => Diagnostic::duplicate_caption_argument(name, span),
            Self::Bibliography => Diagnostic::duplicate_bibliography_property(name, span),
        }
    }

    pub(super) fn unsupported(self, name: &str, span: SourceSpan) -> Diagnostic {
        match self {
            Self::Paragraph => Diagnostic::unsupported_paragraph_argument(name, span),
            Self::Style => Diagnostic::invalid_style_property(
                name,
                "a supported paragraph style property",
                span,
            ),
            Self::TableStyle => {
                Diagnostic::invalid_style_property(name, "a supported table style property", span)
            }
            Self::Table => Diagnostic::unsupported_table_argument(name, span),
            Self::Math => Diagnostic::unsupported_math_argument(name, span),
            Self::Caption => Diagnostic::unsupported_caption_argument(name, span),
            Self::Bibliography => Diagnostic::unsupported_bibliography_property(name, span),
        }
    }
}

impl SurfaceDesugar<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_explicit_paragraph(
        paragraph: syntax::Paragraph,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<Paragraph, Vec<Diagnostic>> {
        let mut diagnostics = Vec::new();
        let (style, format) =
            Self::lower_paragraph_arguments(&paragraph, style_names, &mut diagnostics);
        let content = match paragraph.content() {
            Some(content) => {
                match Self::lower_inline_sequence(
                    content,
                    style_names,
                    content_controls,
                    notes,
                    bookmarks,
                    comments,
                    revisions,
                    story,
                ) {
                    Ok(content) => content,
                    Err(mut errors) => {
                        diagnostics.append(&mut errors);
                        InlineSequence::new()
                    }
                }
            }
            None => InlineSequence::new(),
        };
        if diagnostics.is_empty() {
            Ok(Paragraph::new(
                content,
                style,
                format,
                paragraph.origin(),
                ParagraphSyntaxOrigin::Explicit,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_paragraph_arguments(
        paragraph: &syntax::Paragraph,
        style_names: StyleNames<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (Option<ParagraphStyleId>, ParagraphFormat) {
        let reporter = DiagnosticReporter::Paragraph;
        let mut style = None;
        let mut alignment = None;
        let mut direction = None;
        let mut text_direction = None;
        let mut outline_level = None;
        let mut indentation = ParagraphIndentation::default();
        let mut spacing = ParagraphSpacing::default();
        let mut keep_with_next = None;
        let mut keep_together = None;
        let mut widow_control = None;
        let mut page_break_before = None;
        let mut snap_to_grid = None;
        let mut line_numbering = None;
        let mut hyphenation = None;
        let mut auto_space_latin_asian = None;
        let mut auto_space_asian_numbers = None;
        let mut kinsoku = None;
        let mut overflow_punctuation = None;
        let mut top_line_punctuation = None;
        let mut word_wrap = None;
        let mut adjust_right_indent = None;
        let mut contextual_spacing = None;
        let mut text_alignment = None;
        let mut borders = ParagraphBorders::default();
        let mut shading = None;
        let mut tabs = Vec::new();
        let mut seen = IndexMap::<String, ()>::new();

        for argument in paragraph.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed paragraph argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_paragraph_argument(
                    name,
                    argument_origin,
                ));
                continue;
            }
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed paragraph argument has no value",
                    argument_origin,
                ));
                continue;
            };
            match name {
                "style" => {
                    style = Self::lower_paragraph_style_reference(value, style_names, diagnostics);
                }
                "alignment" => {
                    alignment = Self::lower_paragraph_alignment(value, reporter, diagnostics);
                }
                "direction" => {
                    direction = Self::lower_paragraph_direction(value, reporter, diagnostics);
                }
                "text_direction" => {
                    text_direction =
                        Self::lower_paragraph_text_direction(value, reporter, diagnostics);
                }
                "outline_level" => {
                    outline_level =
                        Self::lower_paragraph_outline_level(value, reporter, diagnostics);
                }
                "indentation" => {
                    indentation = Self::lower_paragraph_indentation(value, reporter, diagnostics);
                }
                "spacing" => {
                    spacing = Self::lower_paragraph_spacing(value, reporter, diagnostics);
                }
                "keep_with_next" => {
                    keep_with_next =
                        Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "keep_together" => {
                    keep_together =
                        Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "widow_control" => {
                    widow_control =
                        Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "page_break_before" => {
                    page_break_before =
                        Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "snap_to_grid" => {
                    snap_to_grid =
                        Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "line_numbering" => {
                    line_numbering =
                        Self::lower_paragraph_line_numbering(value, reporter, diagnostics);
                }
                "hyphenation" => {
                    hyphenation = Self::lower_paragraph_hyphenation(value, reporter, diagnostics);
                }
                "auto_space_latin_asian" => {
                    auto_space_latin_asian =
                        Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "auto_space_asian_numbers" => {
                    auto_space_asian_numbers =
                        Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "kinsoku" => {
                    kinsoku = Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "overflow_punctuation" => {
                    overflow_punctuation =
                        Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "top_line_punctuation" => {
                    top_line_punctuation =
                        Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "word_wrap" => {
                    word_wrap = Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "adjust_right_indent" => {
                    adjust_right_indent =
                        Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "contextual_spacing" => {
                    contextual_spacing =
                        Self::lower_paragraph_boolean(value, name, reporter, diagnostics);
                }
                "text_alignment" => {
                    text_alignment =
                        Self::lower_paragraph_text_alignment(value, reporter, diagnostics);
                }
                "borders" => {
                    borders = Self::lower_paragraph_borders(value, reporter, diagnostics);
                }
                "shading" => {
                    shading = Self::lower_paragraph_shading(value, reporter, diagnostics);
                }
                "tabs" => tabs = Self::lower_paragraph_tabs(value, reporter, diagnostics),
                unsupported => diagnostics.push(Diagnostic::unsupported_paragraph_argument(
                    unsupported,
                    argument_origin,
                )),
            }
        }

        (
            style,
            ParagraphFormat::new(
                alignment,
                direction,
                text_direction,
                outline_level,
                indentation,
                spacing,
                ParagraphPagination::new(
                    keep_with_next,
                    keep_together,
                    widow_control,
                    page_break_before,
                ),
                ParagraphTypography::new((
                    snap_to_grid,
                    line_numbering,
                    hyphenation,
                    auto_space_latin_asian,
                    auto_space_asian_numbers,
                    kinsoku,
                    overflow_punctuation,
                    top_line_punctuation,
                    word_wrap,
                    adjust_right_indent,
                    contextual_spacing,
                    text_alignment,
                )),
                borders,
                shading,
                tabs,
            ),
        )
    }

    pub(super) fn lower_paragraph_style_reference(
        value: syntax::Expression,
        style_names: StyleNames<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphStyleId> {
        let origin = value.origin();
        let Some(reference) = Self::qualified_name(&value) else {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                "style",
                "a typed style reference such as `styles.body`",
                origin,
            ));
            return None;
        };
        if reference == "word.styles.normal" || reference == "styles.normal" {
            return None;
        }
        if let Some(style_name) = reference.strip_prefix("word.styles.") {
            return style_names.resolve_local_paragraph_style(style_name, origin, diagnostics);
        }
        match style_names.resolve_paragraph_style(&reference, origin, diagnostics) {
            Ok(id) => id,
            Err(()) => {
                diagnostics.push(Diagnostic::invalid_paragraph_argument(
                    "style",
                    "a typed style reference such as `styles.body`",
                    origin,
                ));
                None
            }
        }
    }

    pub(super) fn lower_paragraph_alignment(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphAlignment> {
        let alignment =
            Self::dot_variant_text(&expression)
                .as_deref()
                .and_then(|value| match value {
                    "left" => Some(ParagraphAlignment::Left),
                    "center" => Some(ParagraphAlignment::Center),
                    "right" => Some(ParagraphAlignment::Right),
                    "justified" => Some(ParagraphAlignment::Justified),
                    "distributed" => Some(ParagraphAlignment::Distributed),
                    _ => None,
                });
        if alignment.is_none() {
            diagnostics.push(reporter.invalid(
                "alignment",
                "`.left`, `.center`, `.right`, `.justified`, or `.distributed`",
                expression.origin(),
            ));
        }
        alignment
    }

    pub(super) fn lower_paragraph_direction(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphDirection> {
        let variant = Self::dot_variant_text(&expression);
        let direction = variant.as_deref().and_then(|value| match value {
            "ltr" => Some(ParagraphDirection::Ltr),
            "rtl" => Some(ParagraphDirection::Rtl),
            _ => None,
        });
        if direction.is_none() {
            diagnostics.push(reporter.invalid(
                "direction",
                "`.ltr` or `.rtl`",
                expression.origin(),
            ));
        }
        direction
    }

    pub(super) fn lower_paragraph_outline_level(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphOutlineLevel> {
        let outline_level = if let Some(variant) = expression.dot_variant() {
            (variant.text() == "body").then_some(ParagraphOutlineLevel::Body)
        } else {
            (!expression.is_negative())
                .then(|| expression.scalar_token())
                .flatten()
                .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
                .and_then(|token| token.text().parse::<u8>().ok())
                .filter(|level| (1..=9).contains(level))
                .map(ParagraphOutlineLevel::Level)
        };
        if outline_level.is_none() {
            diagnostics.push(reporter.invalid(
                "outline_level",
                "`.body` or an integer from 1 through 9",
                expression.origin(),
            ));
        }
        outline_level
    }

    pub(super) fn lower_paragraph_line_numbering(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphLineNumbering> {
        let variant = Self::dot_variant_text(&expression);
        let line_numbering = variant.as_deref().and_then(|value| match value {
            "include" => Some(ParagraphLineNumbering::Include),
            "suppress" => Some(ParagraphLineNumbering::Suppress),
            _ => None,
        });
        if line_numbering.is_none() {
            diagnostics.push(reporter.invalid(
                "line_numbering",
                "`.include` or `.suppress`",
                expression.origin(),
            ));
        }
        line_numbering
    }

    pub(super) fn lower_paragraph_hyphenation(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<HyphenationMode> {
        let variant = Self::dot_variant_text(&expression);
        let hyphenation = variant.as_deref().and_then(|value| match value {
            "auto" => Some(HyphenationMode::Auto),
            "none" => Some(HyphenationMode::None),
            _ => None,
        });
        if hyphenation.is_none() {
            diagnostics.push(reporter.invalid(
                "hyphenation",
                "`.auto` or `.none`",
                expression.origin(),
            ));
        }
        hyphenation
    }

    pub(super) fn lower_paragraph_text_alignment(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextAlignment> {
        let variant = Self::dot_variant_text(&expression);
        let text_alignment = variant.as_deref().and_then(|value| match value {
            "auto" => Some(TextAlignment::Auto),
            "top" => Some(TextAlignment::Top),
            "center" => Some(TextAlignment::Center),
            "baseline" => Some(TextAlignment::Baseline),
            "bottom" => Some(TextAlignment::Bottom),
            _ => None,
        });
        if text_alignment.is_none() {
            diagnostics.push(reporter.invalid(
                "text_alignment",
                "`.auto`, `.top`, `.center`, `.baseline`, or `.bottom`",
                expression.origin(),
            ));
        }
        text_alignment
    }

    pub(super) fn lower_paragraph_text_direction(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphTextDirection> {
        let variant = Self::dot_variant_text(&expression);
        let text_direction = variant.as_deref().and_then(|value| match value {
            "horizontal" => Some(ParagraphTextDirection::Horizontal),
            "vertical" => Some(ParagraphTextDirection::Vertical),
            "bottom_to_top" => Some(ParagraphTextDirection::BottomToTop),
            "horizontal_rotated" => Some(ParagraphTextDirection::HorizontalRotated),
            "vertical_rotated" => Some(ParagraphTextDirection::VerticalRotated),
            "vertical_left_to_right_rotated" => {
                Some(ParagraphTextDirection::VerticalLeftToRightRotated)
            }
            _ => None,
        });
        if text_direction.is_none() {
            diagnostics.push(reporter.invalid(
                "text_direction",
                "`.horizontal`, `.vertical`, `.bottom_to_top`, `.horizontal_rotated`, `.vertical_rotated`, or `.vertical_left_to_right_rotated`",
                expression.origin(),
            ));
        }
        text_direction
    }

    pub(super) fn lower_paragraph_indentation(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> ParagraphIndentation {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(reporter.invalid(
                "indentation",
                "`{ start: <length>, start_chars: <decimal>, end: <length>, end_chars: <decimal>, first_line: <length>, first_line_chars: <decimal>, hanging: <length>, hanging_chars: <decimal> }` or a subset",
                origin,
            ));
            return ParagraphIndentation::default();
        };
        let mut start = None;
        let mut start_chars = None;
        let mut end = None;
        let mut end_chars = None;
        let mut first_line = None;
        let mut first_line_chars = None;
        let mut hanging = None;
        let mut hanging_chars = None;
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed indentation field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("indentation.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(reporter.duplicate(&qualified, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed indentation field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "start" => {
                    start = Self::lower_signed_absolute_length(
                        value,
                        &qualified,
                        reporter,
                        diagnostics,
                    );
                }
                "start_chars" => {
                    start_chars =
                        Self::lower_character_indent(value, &qualified, reporter, diagnostics);
                }
                "end" => {
                    end = Self::lower_signed_absolute_length(
                        value,
                        &qualified,
                        reporter,
                        diagnostics,
                    );
                }
                "end_chars" => {
                    end_chars =
                        Self::lower_character_indent(value, &qualified, reporter, diagnostics);
                }
                "first_line" => {
                    first_line = Self::lower_nonnegative_absolute_length(
                        value,
                        &qualified,
                        reporter,
                        diagnostics,
                    );
                }
                "first_line_chars" => {
                    first_line_chars =
                        Self::lower_character_indent(value, &qualified, reporter, diagnostics);
                }
                "hanging" => {
                    hanging = Self::lower_nonnegative_absolute_length(
                        value,
                        &qualified,
                        reporter,
                        diagnostics,
                    );
                }
                "hanging_chars" => {
                    hanging_chars =
                        Self::lower_character_indent(value, &qualified, reporter, diagnostics);
                }
                _ => diagnostics.push(reporter.unsupported(&qualified, field_origin)),
            }
        }
        for (absolute, character) in [
            (start.is_some(), start_chars.is_some()),
            (end.is_some(), end_chars.is_some()),
            (first_line.is_some(), first_line_chars.is_some()),
            (hanging.is_some(), hanging_chars.is_some()),
        ] {
            if absolute && character {
                diagnostics.push(reporter.invalid(
                    "indentation",
                    "an axis may use an absolute length or its character-count form, not both",
                    origin,
                ));
            }
        }
        if (first_line.is_some() || first_line_chars.is_some())
            && (hanging.is_some() || hanging_chars.is_some())
        {
            diagnostics.push(reporter.invalid(
                "indentation",
                "a record containing at most one of `first_line`, `first_line_chars` and at most one of `hanging`, `hanging_chars`",
                origin,
            ));
        }
        ParagraphIndentation::new(
            start,
            start_chars,
            end,
            end_chars,
            first_line,
            first_line_chars,
            hanging,
            hanging_chars,
        )
    }

    pub(super) fn lower_character_indent(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<CharacterIndent> {
        let origin = expression.origin();
        let character_indent = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| {
                matches!(
                    token.kind(),
                    syntax::SyntaxKind::IntegerLiteral | syntax::SyntaxKind::DecimalLiteral
                )
            })
            .and_then(|token| {
                let raw = token.text();
                let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
                if fraction.len() > 2 {
                    return None;
                }
                let fraction_len = fraction.len();
                let whole = whole.parse::<i64>().ok()?;
                let fraction = if fraction.is_empty() {
                    0
                } else {
                    fraction.parse::<i64>().ok()?
                };
                let scale = [1_i64, 10, 100][fraction_len];
                let hundredths = whole
                    .checked_mul(100)?
                    .checked_add(fraction.checked_mul(100 / scale)?)?;
                u32::try_from(hundredths)
                    .ok()
                    .and_then(CharacterIndent::new)
            });
        if character_indent.is_none() {
            diagnostics.push(reporter.invalid(
                name,
                "a nonnegative decimal with at most two fractional digits from 0 through 21474836.47 characters",
                origin,
            ));
        }
        character_indent
    }

    pub(super) fn lower_paragraph_spacing(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> ParagraphSpacing {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(reporter.invalid(
                "spacing",
                "`{ before: <length>, before_lines: <decimal>, after: <length>, after_lines: <decimal>, line: { <rule>: <value> } }` or a subset",
                origin,
            ));
            return ParagraphSpacing::default();
        };
        let mut before = None;
        let mut before_lines = None;
        let mut after = None;
        let mut after_lines = None;
        let mut line = None;
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed spacing field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("spacing.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(reporter.duplicate(&qualified, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed spacing field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "before" => {
                    before = Self::lower_nonnegative_absolute_length(
                        value,
                        &qualified,
                        reporter,
                        diagnostics,
                    );
                }
                "before_lines" => {
                    before_lines =
                        Self::lower_line_unit_spacing(value, &qualified, reporter, diagnostics);
                }
                "after" => {
                    after = Self::lower_nonnegative_absolute_length(
                        value,
                        &qualified,
                        reporter,
                        diagnostics,
                    );
                }
                "after_lines" => {
                    after_lines =
                        Self::lower_line_unit_spacing(value, &qualified, reporter, diagnostics);
                }
                "line" => line = Self::lower_paragraph_line_spacing(value, reporter, diagnostics),
                _ => diagnostics.push(reporter.unsupported(&qualified, field_origin)),
            }
        }
        ParagraphSpacing::new(before, before_lines, after, after_lines, line)
    }

    fn lower_line_unit_spacing(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<LineUnitSpacing> {
        let origin = expression.origin();
        let line_units = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| {
                matches!(
                    token.kind(),
                    syntax::SyntaxKind::IntegerLiteral | syntax::SyntaxKind::DecimalLiteral
                )
            })
            .and_then(|token| {
                let raw = token.text();
                let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
                if fraction.len() > 2 {
                    return None;
                }
                let fraction_len = fraction.len();
                let whole = whole.parse::<i64>().ok()?;
                let fraction = if fraction.is_empty() {
                    0
                } else {
                    fraction.parse::<i64>().ok()?
                };
                let scale = [1_i64, 10, 100][fraction_len];
                let hundredths = whole
                    .checked_mul(100)?
                    .checked_add(fraction.checked_mul(100 / scale)?)?;
                u32::try_from(hundredths)
                    .ok()
                    .and_then(LineUnitSpacing::new)
            });
        if line_units.is_none() {
            diagnostics.push(reporter.invalid(
                name,
                "a nonnegative decimal with at most two fractional digits from 0 through 316.80 lines",
                origin,
            ));
        }
        line_units
    }

    fn lower_paragraph_line_spacing(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<LineSpacing> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(reporter.invalid(
                "spacing.line",
                "`{ multiple: <positive number> }`, `{ exact: <length> }`, or `{ at_least: <length> }`",
                origin,
            ));
            return None;
        };
        let mut result = None;
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed line-spacing field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("spacing.line.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(reporter.duplicate(&qualified, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed line-spacing field has no value",
                    field_origin,
                ));
                continue;
            };
            let candidate = match name {
                "multiple" => Self::lower_line_multiple(value, reporter, diagnostics),
                "exact" => Self::lower_paragraph_length(value, &qualified, reporter, diagnostics)
                    .map(LineSpacing::Exact),
                "at_least" => {
                    Self::lower_paragraph_length(value, &qualified, reporter, diagnostics)
                        .map(LineSpacing::AtLeast)
                }
                _ => {
                    diagnostics.push(reporter.unsupported(&qualified, field_origin));
                    None
                }
            };
            if result.is_some() && candidate.is_some() {
                diagnostics.push(reporter.invalid(
                    "spacing.line",
                    "a record containing exactly one line-spacing rule",
                    origin,
                ));
            } else if candidate.is_some() {
                result = candidate;
            }
        }
        if seen.is_empty() {
            diagnostics.push(reporter.invalid(
                "spacing.line",
                "a record containing exactly one line-spacing rule",
                origin,
            ));
        }
        result
    }

    fn lower_line_multiple(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<LineSpacing> {
        let value = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| {
                matches!(
                    token.kind(),
                    syntax::SyntaxKind::IntegerLiteral | syntax::SyntaxKind::DecimalLiteral
                )
            })
            .and_then(|token| Self::parse_positive_decimal(token.text()))
            .filter(|(numerator, denominator)| {
                Self::round_scaled(*numerator, *denominator, 240, 1)
                    .and_then(|value| u32::try_from(value).ok())
                    .is_some_and(|value| value > 0)
            });
        if let Some((numerator, denominator)) = value {
            Some(LineSpacing::Multiple {
                numerator,
                denominator,
            })
        } else {
            diagnostics.push(reporter.invalid(
                "spacing.line.multiple",
                "a positive, representable integer or decimal",
                expression.origin(),
            ));
            None
        }
    }

    pub(super) fn lower_paragraph_boolean(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        let identifier = Self::paragraph_identifier(&expression);
        let value = identifier.as_deref().and_then(|value| match value {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        });
        if value.is_none() {
            diagnostics.push(reporter.invalid(name, "`true` or `false`", expression.origin()));
        }
        value
    }

    pub(super) fn dot_variant_text(expression: &syntax::Expression) -> Option<String> {
        expression
            .dot_variant()
            .map(|token| token.text().to_owned())
    }

    pub(super) fn paragraph_identifier(expression: &syntax::Expression) -> Option<String> {
        (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| {
                matches!(
                    token.kind(),
                    syntax::SyntaxKind::Identifier | syntax::SyntaxKind::NoneKeyword
                )
            })
            .map(|token| token.text().to_owned())
    }

    pub(super) fn lower_paragraph_length(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        let length = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
            .and_then(|token| {
                let (number, unit) = Self::split_absolute_length(token.text())?;
                let (numerator, denominator) = Self::parse_positive_decimal(number)?;
                Self::length_to_twips(numerator, denominator, unit)?;
                Some(Length::new(numerator, denominator, unit))
            });
        if length.is_none() {
            diagnostics.push(reporter.invalid(
                name,
                "a positive absolute length in `pt`, `mm`, `cm`, or `in`",
                expression.origin(),
            ));
        }
        length
    }

    pub(super) fn lower_signed_absolute_length(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<SignedLength> {
        let negative = expression.is_negative();
        let length = expression
            .scalar_token()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
            .and_then(|token| {
                let (number, unit) = Self::split_absolute_length(token.text())?;
                let (numerator, denominator) = Self::parse_nonnegative_decimal(number)?;
                let twips = Self::length_to_nonnegative_twips(numerator, denominator, unit)?;
                (twips <= 31_680).then(|| {
                    SignedLength::new(
                        negative && twips > 0,
                        Length::new(numerator, denominator, unit),
                    )
                })
            });
        if length.is_none() {
            diagnostics.push(reporter.invalid(
                name,
                "a signed absolute length in `pt`, `mm`, `cm`, or `in` from -31680 through 31680 twips",
                expression.origin(),
            ));
        }
        length
    }

    pub(super) fn lower_nonnegative_absolute_length(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        let length = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
            .and_then(|token| {
                let (number, unit) = Self::split_absolute_length(token.text())?;
                let (numerator, denominator) = Self::parse_nonnegative_decimal(number)?;
                Self::length_to_nonnegative_twips(numerator, denominator, unit)?;
                Some(Length::new(numerator, denominator, unit))
            });
        if length.is_none() {
            diagnostics.push(reporter.invalid(
                name,
                "a nonnegative absolute length in `pt`, `mm`, `cm`, or `in`",
                expression.origin(),
            ));
        }
        length
    }

    pub(super) fn lower_paragraph_borders(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> ParagraphBorders {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(reporter.invalid(
                "borders",
                "a record with sides `top`, `left`, `bottom`, `right`, `between`, or `bar`",
                origin,
            ));
            return ParagraphBorders::default();
        };
        let mut top = None;
        let mut left = None;
        let mut bottom = None;
        let mut right = None;
        let mut between = None;
        let mut bar = None;
        let mut seen = IndexMap::<String, ()>::new();
        let diagnostics_before = diagnostics.len();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed borders field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("borders.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(reporter.duplicate(&qualified, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed borders field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "top" => {
                    top = Self::lower_paragraph_border(value, &qualified, reporter, diagnostics)
                }
                "left" => {
                    left = Self::lower_paragraph_border(value, &qualified, reporter, diagnostics);
                }
                "bottom" => {
                    bottom = Self::lower_paragraph_border(value, &qualified, reporter, diagnostics);
                }
                "right" => {
                    right = Self::lower_paragraph_border(value, &qualified, reporter, diagnostics);
                }
                "between" => {
                    between =
                        Self::lower_paragraph_border(value, &qualified, reporter, diagnostics);
                }
                "bar" => {
                    bar = Self::lower_paragraph_border(value, &qualified, reporter, diagnostics)
                }
                _ => diagnostics.push(reporter.unsupported(&qualified, field_origin)),
            }
        }
        if diagnostics.len() == diagnostics_before
            && top.is_none()
            && left.is_none()
            && bottom.is_none()
            && right.is_none()
            && between.is_none()
            && bar.is_none()
        {
            diagnostics.push(reporter.invalid(
                "borders",
                "a record with at least one of `top`, `left`, `bottom`, `right`, `between`, or `bar`",
                origin,
            ));
        }
        ParagraphBorders::new(top, left, bottom, right, between, bar)
    }

    pub(super) fn lower_paragraph_border(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphBorder> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(reporter.invalid(
                name,
                "a record `{ style: .<kind>, size: <length>, space: <length>, color: <color> }`",
                origin,
            ));
            return None;
        };
        let mut style = None;
        let mut size = None;
        let mut space = None;
        let mut color = None;
        let mut seen = IndexMap::<String, ()>::new();
        let diagnostics_before = diagnostics.len();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed border field has no name",
                    field_origin,
                ));
                continue;
            };
            let field_name = name_token.text();
            let qualified = format!("{name}.{field_name}");
            if seen.insert(field_name.to_owned(), ()).is_some() {
                diagnostics.push(reporter.duplicate(&qualified, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed border field has no value",
                    field_origin,
                ));
                continue;
            };
            match field_name {
                "style" => {
                    style = Self::lower_border_style(value, &qualified, reporter, diagnostics);
                }
                "size" => {
                    size = Self::lower_border_size(value, &qualified, reporter, diagnostics);
                }
                "space" => {
                    space = Self::lower_border_space(value, &qualified, reporter, diagnostics);
                }
                "color" => {
                    color = Self::lower_paragraph_color(value, &qualified, reporter, diagnostics);
                }
                _ => diagnostics.push(reporter.unsupported(&qualified, field_origin)),
            }
        }
        let Some(style) = style else {
            if diagnostics.len() == diagnostics_before {
                diagnostics.push(reporter.invalid(
                    &format!("{name}.style"),
                    "a required border style",
                    origin,
                ));
            }
            return None;
        };
        Some(ParagraphBorder::new(style, size, space, color))
    }

    fn lower_border_style(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<BorderStyle> {
        let variant = Self::dot_variant_text(&expression);
        let style = variant.as_deref().and_then(|value| match value {
            "none" => Some(BorderStyle::None),
            "single" => Some(BorderStyle::Single),
            "thick" => Some(BorderStyle::Thick),
            "double" => Some(BorderStyle::Double),
            "dotted" => Some(BorderStyle::Dotted),
            "dashed" => Some(BorderStyle::Dashed),
            "dot_dash" => Some(BorderStyle::DotDash),
            "dot_dot_dash" => Some(BorderStyle::DotDotDash),
            "triple" => Some(BorderStyle::Triple),
            "thin_thick_small_gap" => Some(BorderStyle::ThinThickSmallGap),
            "thick_thin_small_gap" => Some(BorderStyle::ThickThinSmallGap),
            "thin_thick_thin_small_gap" => Some(BorderStyle::ThinThickThinSmallGap),
            "thin_thick_medium_gap" => Some(BorderStyle::ThinThickMediumGap),
            "thick_thin_medium_gap" => Some(BorderStyle::ThickThinMediumGap),
            "thin_thick_thin_medium_gap" => Some(BorderStyle::ThinThickThinMediumGap),
            "thin_thick_large_gap" => Some(BorderStyle::ThinThickLargeGap),
            "thick_thin_large_gap" => Some(BorderStyle::ThickThinLargeGap),
            "thin_thick_thin_large_gap" => Some(BorderStyle::ThinThickThinLargeGap),
            "wave" => Some(BorderStyle::Wave),
            "double_wave" => Some(BorderStyle::DoubleWave),
            "dash_small_gap" => Some(BorderStyle::DashSmallGap),
            "dash_dot_stroked" => Some(BorderStyle::DashDotStroked),
            "three_d_emboss" => Some(BorderStyle::ThreeDEmboss),
            "three_d_engrave" => Some(BorderStyle::ThreeDEngrave),
            "outset" => Some(BorderStyle::Outset),
            "inset" => Some(BorderStyle::Inset),
            _ => None,
        });
        if style.is_none() {
            diagnostics.push(reporter.invalid(
                name,
                concat!(
                    "one of `.none`, `.single`, `.thick`, `.double`, `.dotted`, `.dashed`, ",
                    "`.dot_dash`, `.dot_dot_dash`, `.triple`, `.thin_thick_small_gap`, ",
                    "`.thick_thin_small_gap`, `.thin_thick_thin_small_gap`, ",
                    "`.thin_thick_medium_gap`, `.thick_thin_medium_gap`, ",
                    "`.thin_thick_thin_medium_gap`, `.thin_thick_large_gap`, ",
                    "`.thick_thin_large_gap`, `.thin_thick_thin_large_gap`, `.wave`, ",
                    "`.double_wave`, `.dash_small_gap`, `.dash_dot_stroked`, ",
                    "`.three_d_emboss`, `.three_d_engrave`, `.outset`, or `.inset`"
                ),
                expression.origin(),
            ));
        }
        style
    }

    fn lower_border_size(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<BorderSize> {
        let origin = expression.origin();
        let length = Self::lower_paragraph_length(expression, name, reporter, diagnostics)?;
        let (numerator, denominator, unit) = length.into_parts();
        let (factor_numerator, factor_denominator) = match unit {
            LengthUnit::Points => (8, 1),
            LengthUnit::Millimeters => (2_880, 127),
            LengthUnit::Centimeters => (28_800, 127),
            LengthUnit::Inches => (5_760, 1),
        };
        let size = Self::round_scaled(numerator, denominator, factor_numerator, factor_denominator)
            .and_then(|value| u8::try_from(value).ok())
            .and_then(BorderSize::new);
        if size.is_none() {
            diagnostics.push(reporter.invalid(
                name,
                "a positive length from 0.25pt through 12pt that rounds to an integer eighth-point from 2 through 96",
                origin,
            ));
        }
        size
    }

    fn lower_border_space(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<BorderSpace> {
        let origin = expression.origin();
        let length = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
            .and_then(|token| {
                let (number, unit) = Self::split_absolute_length(token.text())?;
                let (numerator, denominator) = Self::parse_nonnegative_decimal(number)?;
                Self::length_to_nonnegative_twips(numerator, denominator, unit)?;
                Some(Length::new(numerator, denominator, unit))
            });
        let Some(length) = length else {
            diagnostics.push(reporter.invalid(
                name,
                "a nonnegative absolute length in `pt`, `mm`, `cm`, or `in`",
                origin,
            ));
            return None;
        };
        let (numerator, denominator, unit) = length.into_parts();
        let (factor_numerator, factor_denominator) = match unit {
            LengthUnit::Points => (1, 1),
            LengthUnit::Millimeters => (360, 127),
            LengthUnit::Centimeters => (3_600, 127),
            LengthUnit::Inches => (720, 1),
        };
        let space =
            Self::round_scaled(numerator, denominator, factor_numerator, factor_denominator)
                .and_then(|value| u8::try_from(value).ok())
                .and_then(BorderSpace::new);
        if space.is_none() {
            diagnostics.push(reporter.invalid(
                name,
                "a nonnegative length from 0pt through 31pt that rounds to an integer point from 0 through 31",
                expression.origin(),
            ));
        }
        space
    }

    pub(super) fn lower_paragraph_color(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphColor> {
        let origin = expression.origin();
        let color = if let Some(variant) = expression.dot_variant() {
            (variant.text() == "auto").then_some(ParagraphColor::Auto)
        } else {
            (!expression.is_negative())
                .then(|| expression.scalar_token())
                .flatten()
                .filter(|token| token.kind() == syntax::SyntaxKind::ColorLiteral)
                .and_then(|token| {
                    let raw = token.text();
                    (raw.len() == 7)
                        .then(|| u32::from_str_radix(&raw[1..], 16).ok())
                        .flatten()
                        .and_then(RgbColor::new)
                        .map(ParagraphColor::Rgb)
                })
        };
        if color.is_none() {
            diagnostics.push(reporter.invalid(name, "a `#RRGGBB` color or `.auto`", origin));
        }
        color
    }

    pub(super) fn lower_paragraph_shading(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphShading> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(reporter.invalid(
                "shading",
                "a record `{ fill: <color>, color: <color>, pattern: .<kind> }`",
                origin,
            ));
            return None;
        };
        let mut fill = None;
        let mut color = None;
        let mut pattern = None;
        let mut seen = IndexMap::<String, ()>::new();
        let diagnostics_before = diagnostics.len();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed shading field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("shading.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(reporter.duplicate(&qualified, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed shading field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "fill" => {
                    fill = Self::lower_paragraph_color(value, &qualified, reporter, diagnostics);
                }
                "color" => {
                    color = Self::lower_paragraph_color(value, &qualified, reporter, diagnostics);
                }
                "pattern" => {
                    pattern = Self::lower_shading_pattern(value, &qualified, reporter, diagnostics);
                }
                _ => diagnostics.push(reporter.unsupported(&qualified, field_origin)),
            }
        }
        let Some(pattern) = pattern else {
            if diagnostics.len() == diagnostics_before {
                diagnostics.push(reporter.invalid(
                    "shading.pattern",
                    "a required shading pattern",
                    origin,
                ));
            }
            return None;
        };
        Some(ParagraphShading::new(fill, color, pattern))
    }

    pub(super) fn lower_shading_pattern(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ShadingPattern> {
        let variant = Self::dot_variant_text(&expression);
        let pattern = variant.as_deref().and_then(|value| match value {
            "clear" => Some(ShadingPattern::Clear),
            "solid" => Some(ShadingPattern::Solid),
            "percent_5" => Some(ShadingPattern::Percent5),
            "percent_10" => Some(ShadingPattern::Percent10),
            "percent_20" => Some(ShadingPattern::Percent20),
            "percent_25" => Some(ShadingPattern::Percent25),
            "percent_50" => Some(ShadingPattern::Percent50),
            "percent_75" => Some(ShadingPattern::Percent75),
            _ => None,
        });
        if pattern.is_none() {
            diagnostics.push(reporter.invalid(
                name,
                "`.clear`, `.solid`, `.percent_5`, `.percent_10`, `.percent_20`, `.percent_25`, `.percent_50`, or `.percent_75`",
                expression.origin(),
            ));
        }
        pattern
    }

    fn validated_length_twips(length: Length) -> u32 {
        let (numerator, denominator, unit) = length.into_parts();
        Self::length_to_twips(numerator, denominator, unit)
            .expect("paragraph length validation guarantees representable twips")
    }
}
