use super::*;
mod tabs;

impl SurfaceDesugar {
    pub(super) fn lower_explicit_paragraph(
        paragraph: syntax::Paragraph,
        style_names: &IndexMap<String, ParagraphStyleId>,
    ) -> Result<Paragraph, Vec<Diagnostic>> {
        let mut diagnostics = Vec::new();
        let (style, format) =
            Self::lower_paragraph_arguments(&paragraph, style_names, &mut diagnostics);
        let content = match paragraph.content() {
            Some(content) => match Self::lower_inline_sequence(content) {
                Ok(content) => content,
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    InlineSequence::new()
                }
            },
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
        style_names: &IndexMap<String, ParagraphStyleId>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (Option<ParagraphStyleId>, ParagraphFormat) {
        let mut style = None;
        let mut alignment = None;
        let mut indentation = ParagraphIndentation::default();
        let mut spacing = ParagraphSpacing::default();
        let mut keep_with_next = None;
        let mut keep_together = None;
        let mut widow_control = None;
        let mut page_break_before = None;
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
                    alignment = Self::lower_paragraph_alignment(value, diagnostics);
                }
                "indentation" => {
                    indentation = Self::lower_paragraph_indentation(value, diagnostics);
                }
                "spacing" => {
                    spacing = Self::lower_paragraph_spacing(value, diagnostics);
                }
                "keep_with_next" => {
                    keep_with_next = Self::lower_paragraph_boolean(value, name, diagnostics);
                }
                "keep_together" => {
                    keep_together = Self::lower_paragraph_boolean(value, name, diagnostics);
                }
                "widow_control" => {
                    widow_control = Self::lower_paragraph_boolean(value, name, diagnostics);
                }
                "page_break_before" => {
                    page_break_before = Self::lower_paragraph_boolean(value, name, diagnostics);
                }
                "tabs" => tabs = Self::lower_paragraph_tabs(value, diagnostics),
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
                indentation,
                spacing,
                ParagraphPagination::new(
                    keep_with_next,
                    keep_together,
                    widow_control,
                    page_break_before,
                ),
                tabs,
            ),
        )
    }

    fn lower_paragraph_style_reference(
        value: syntax::Expression,
        style_names: &IndexMap<String, ParagraphStyleId>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphStyleId> {
        let Some(reference) = Self::qualified_name(&value) else {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                "style",
                "a typed style reference such as `styles.body`",
                value.origin(),
            ));
            return None;
        };
        let Some(style_name) = reference
            .strip_prefix("styles.")
            .or_else(|| reference.strip_prefix("word.styles."))
        else {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                "style",
                "a typed style reference such as `styles.body`",
                value.origin(),
            ));
            return None;
        };
        if style_name == "normal" {
            None
        } else if let Some(id) = style_names.get(style_name) {
            Some(*id)
        } else {
            diagnostics.push(Diagnostic::unknown_style(style_name, value.origin()));
            None
        }
    }

    fn lower_paragraph_alignment(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphAlignment> {
        let alignment = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::Identifier)
            .and_then(|token| match token.text() {
                "left" => Some(ParagraphAlignment::Left),
                "center" => Some(ParagraphAlignment::Center),
                "right" => Some(ParagraphAlignment::Right),
                "justified" => Some(ParagraphAlignment::Justified),
                _ => None,
            });
        if alignment.is_none() {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                "alignment",
                "`left`, `center`, `right`, or `justified`",
                expression.origin(),
            ));
        }
        alignment
    }

    fn lower_paragraph_indentation(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> ParagraphIndentation {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                "indentation",
                "`(start: <length>, end: <length>, first_line: <length>)` or a subset",
                origin,
            ));
            return ParagraphIndentation::default();
        };
        let mut start = None;
        let mut end = None;
        let mut first_line = None;
        let mut hanging = None;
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
                diagnostics.push(Diagnostic::duplicate_paragraph_argument(
                    &qualified,
                    field_origin,
                ));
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
                "start" => start = Self::lower_paragraph_length(value, &qualified, diagnostics),
                "end" => end = Self::lower_paragraph_length(value, &qualified, diagnostics),
                "first_line" => {
                    first_line = Self::lower_paragraph_length(value, &qualified, diagnostics);
                }
                "hanging" => {
                    hanging = Self::lower_paragraph_length(value, &qualified, diagnostics);
                }
                unsupported => diagnostics.push(Diagnostic::unsupported_paragraph_argument(
                    &format!("indentation.{unsupported}"),
                    field_origin,
                )),
            }
        }
        if first_line.is_some() && hanging.is_some() {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                "indentation",
                "a record containing at most one of `first_line` and `hanging`",
                origin,
            ));
        }
        ParagraphIndentation::new(start, end, first_line, hanging)
    }

    fn lower_paragraph_spacing(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> ParagraphSpacing {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                "spacing",
                "`(before: <length>, after: <length>, line: (<rule>: <value>))` or a subset",
                origin,
            ));
            return ParagraphSpacing::default();
        };
        let mut before = None;
        let mut after = None;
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
                diagnostics.push(Diagnostic::duplicate_paragraph_argument(
                    &qualified,
                    field_origin,
                ));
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
                "before" => before = Self::lower_paragraph_length(value, &qualified, diagnostics),
                "after" => after = Self::lower_paragraph_length(value, &qualified, diagnostics),
                "line" => line = Self::lower_paragraph_line_spacing(value, diagnostics),
                unsupported => diagnostics.push(Diagnostic::unsupported_paragraph_argument(
                    &format!("spacing.{unsupported}"),
                    field_origin,
                )),
            }
        }
        ParagraphSpacing::new(before, after, line)
    }

    fn lower_paragraph_line_spacing(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<LineSpacing> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                "spacing.line",
                "`(multiple: <positive number>)`, `(exact: <length>)`, or `(at_least: <length>)`",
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
                diagnostics.push(Diagnostic::duplicate_paragraph_argument(
                    &qualified,
                    field_origin,
                ));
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
                "multiple" => Self::lower_line_multiple(value, diagnostics),
                "exact" => Self::lower_paragraph_length(value, &qualified, diagnostics)
                    .map(LineSpacing::Exact),
                "at_least" => Self::lower_paragraph_length(value, &qualified, diagnostics)
                    .map(LineSpacing::AtLeast),
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_paragraph_argument(
                        &format!("spacing.line.{unsupported}"),
                        field_origin,
                    ));
                    None
                }
            };
            if result.is_some() && candidate.is_some() {
                diagnostics.push(Diagnostic::invalid_paragraph_argument(
                    "spacing.line",
                    "a record containing exactly one line-spacing rule",
                    origin,
                ));
            } else if candidate.is_some() {
                result = candidate;
            }
        }
        if seen.is_empty() {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                "spacing.line",
                "a record containing exactly one line-spacing rule",
                origin,
            ));
        }
        result
    }

    fn lower_line_multiple(
        expression: syntax::Expression,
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
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                "spacing.line.multiple",
                "a positive, representable integer or decimal",
                expression.origin(),
            ));
            None
        }
    }

    fn lower_paragraph_boolean(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        let identifier = Self::paragraph_identifier(&expression);
        let value = identifier.as_deref().and_then(|value| match value {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                name,
                "`true` or `false`",
                expression.origin(),
            ));
        }
        value
    }

    fn paragraph_identifier(expression: &syntax::Expression) -> Option<String> {
        (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::Identifier)
            .map(|token| token.text().to_owned())
    }

    fn lower_paragraph_length(
        expression: syntax::Expression,
        name: &str,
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
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                name,
                "a positive absolute length in `pt`, `mm`, `cm`, or `in`",
                expression.origin(),
            ));
        }
        length
    }

    fn validated_length_twips(length: Length) -> u32 {
        let (numerator, denominator, unit) = length.into_parts();
        Self::length_to_twips(numerator, denominator, unit)
            .expect("paragraph length validation guarantees representable twips")
    }
}
