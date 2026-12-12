use super::*;
use crate::math::{
    LatexMathParser, MathAlignment, MathBreakBinary, MathBreakBinarySub, MathExpr,
    MathLimitLocation,
};

impl SurfaceDesugar<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_math_block(
        math: syntax::MathBlock,
        style_names: StyleNames<'_>,
        content_controls: &ContentControlContext<'_>,
        bookmarks: &mut BookmarkCatalog,
        story: ContentStory,
    ) -> Result<MathBlock, Vec<Diagnostic>> {
        let origin = math.origin();
        let mut diagnostics = Vec::new();
        let mut alignment = MathAlignment::Center;
        let mut number = MathNumber::None;
        let mut auto_chapter_level: Option<u8> = None;
        let mut auto_chapter_separator: Option<String> = None;
        let mut auto_format: Option<SeqNumberFormat> = None;
        let mut auto_restart: Option<u32> = None;
        let mut label_name: Option<BookmarkName> = None;
        let mut style: Option<ParagraphStyleId> = None;
        let mut spacing = ParagraphSpacing::default();
        let mut font_size: Option<FontSize> = None;
        let mut color: Option<RgbColor> = None;
        let mut expr_arg: Option<(String, SourceSpan)> = None;
        let mut seen = IndexMap::<String, ()>::new();

        for argument in math.call_arguments() {
            let argument_origin = argument.origin();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed math argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let Some(name_token) = argument.name() else {
                if seen.insert("expr".to_owned(), ()).is_some() {
                    diagnostics.push(Diagnostic::duplicate_math_argument("expr", argument_origin));
                    continue;
                }
                expr_arg =
                    Self::lower_math_string_arg(value, "expr", content_controls, &mut diagnostics);
                continue;
            };
            let name = name_token.text();
            let name_span = SourceSpan::from_range(name_token.text_range());
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_math_argument(name, name_span));
                continue;
            }
            match name {
                "expr" => {
                    expr_arg = Self::lower_math_string_arg(
                        value,
                        name,
                        content_controls,
                        &mut diagnostics,
                    );
                }
                "alignment" => {
                    let parsed = Self::dot_variant_text(&value).and_then(|v| match v.as_str() {
                        "center" => Some(MathAlignment::Center),
                        "center_group" => Some(MathAlignment::CenterGroup),
                        "left" => Some(MathAlignment::Left),
                        "right" => Some(MathAlignment::Right),
                        _ => None,
                    });
                    if let Some(parsed) = parsed {
                        alignment = parsed;
                    } else {
                        diagnostics.push(Diagnostic::invalid_math_argument(
                            name,
                            "`.center`, `.center_group`, `.left`, or `.right`",
                            value.origin(),
                        ));
                    }
                }
                "number" => {
                    if Self::dot_variant_text(&value).as_deref() == Some("auto") {
                        number = MathNumber::Auto(AutoMathNumber::default());
                    } else if let Some((text, span)) =
                        Self::lower_math_string_arg(value, name, content_controls, &mut diagnostics)
                    {
                        if text.is_empty() {
                            diagnostics.push(Diagnostic::invalid_math_argument(
                                name,
                                "a non-empty string or `.auto`",
                                span,
                            ));
                        } else {
                            let mut provenance = TextProvenance::new();
                            provenance.push(0, text.len(), span);
                            number = MathNumber::Literal(TextFragment::from_source(
                                text, provenance, span,
                            ));
                        }
                    }
                }
                "chapter_level" => {
                    let parsed = (!value.is_negative())
                        .then(|| value.scalar_token())
                        .flatten()
                        .filter(|t| t.kind() == syntax::SyntaxKind::IntegerLiteral)
                        .and_then(|t| t.text().parse::<u8>().ok())
                        .filter(|&v| (1..=9).contains(&v));
                    if let Some(level) = parsed {
                        auto_chapter_level = Some(level);
                    } else {
                        diagnostics.push(Diagnostic::invalid_math_argument(
                            name,
                            "an integer heading level from `1` to `9`",
                            value.origin(),
                        ));
                    }
                }
                "chapter_separator" => {
                    if let Some((text, _)) =
                        Self::lower_math_string_arg(value, name, content_controls, &mut diagnostics)
                    {
                        auto_chapter_separator = Some(text);
                    }
                }
                "format" => {
                    let parsed = Self::dot_variant_text(&value)
                        .and_then(|v| SeqNumberFormat::from_variant(&v));
                    if let Some(fmt) = parsed {
                        auto_format = Some(fmt);
                    } else {
                        diagnostics.push(Diagnostic::invalid_math_argument(
                            name,
                            "`.arabic`, `.upper_roman`, `.lower_roman`, `.upper_letter`, or `.lower_letter`",
                            value.origin(),
                        ));
                    }
                }
                "restart" => {
                    let parsed = (!value.is_negative())
                        .then(|| value.scalar_token())
                        .flatten()
                        .filter(|t| t.kind() == syntax::SyntaxKind::IntegerLiteral)
                        .and_then(|t| t.text().parse::<u32>().ok())
                        .filter(|&v| v >= 1);
                    if let Some(val) = parsed {
                        auto_restart = Some(val);
                    } else {
                        diagnostics.push(Diagnostic::invalid_math_argument(
                            name,
                            "a positive integer",
                            value.origin(),
                        ));
                    }
                }
                "label" => {
                    if let Some((text, span)) =
                        Self::lower_math_string_arg(value, name, content_controls, &mut diagnostics)
                    {
                        if text.is_empty() {
                            diagnostics.push(Diagnostic::invalid_math_argument(
                                name,
                                "a non-empty bookmark name string",
                                span,
                            ));
                        } else {
                            label_name = Some(BookmarkName::new(text, span));
                        }
                    }
                }
                "style" => {
                    style =
                        Self::lower_paragraph_style_reference(value, style_names, &mut diagnostics);
                }
                "spacing" => {
                    spacing = Self::lower_paragraph_spacing(
                        value,
                        DiagnosticReporter::Math,
                        &mut diagnostics,
                    );
                }
                "size" => {
                    font_size = Self::lower_font_size(value, &mut diagnostics);
                }
                "color" => {
                    color = Self::lower_rgb_color(value, "color", false, &mut diagnostics);
                }
                "display" => {
                    // Accepted for symmetry with inline @math; display blocks are always display.
                    let _ =
                        Self::lower_math_bool_arg(value, name, content_controls, &mut diagnostics);
                }
                _ => diagnostics.push(Diagnostic::unsupported_math_argument(name, name_span)),
            }
        }

        let expression = Self::resolve_math_expression(
            math.has_body(),
            math.content_token(),
            expr_arg,
            origin,
            &mut diagnostics,
        );

        let label = if let Some(name) = label_name {
            let story_allowed = match story {
                ContentStory::Main | ContentStory::HeaderFooter | ContentStory::CommentAnchor => {
                    true
                }
                ContentStory::Note => {
                    diagnostics.push(Diagnostic::bookmark_in_unsupported_story(
                        "notes",
                        name.origin(),
                    ));
                    false
                }
                ContentStory::CommentBody => {
                    diagnostics.push(Diagnostic::bookmark_in_unsupported_story(
                        "comments",
                        name.origin(),
                    ));
                    false
                }
                ContentStory::TextBox => {
                    diagnostics.push(Diagnostic::bookmark_in_unsupported_story(
                        "text boxes",
                        name.origin(),
                    ));
                    false
                }
            };
            if story_allowed {
                let duplicate_name = name.value().to_owned();
                let duplicate_origin = name.origin();
                match bookmarks.register(name) {
                    Ok(id) => Some(id),
                    Err(_) => {
                        diagnostics.push(Diagnostic::duplicate_bookmark(
                            &duplicate_name,
                            duplicate_origin,
                        ));
                        None
                    }
                }
            } else {
                None
            }
        } else {
            None
        };

        if let MathNumber::Auto(ref mut auto) = number {
            auto.chapter_level = auto_chapter_level;
            auto.chapter_separator = auto_chapter_separator;
            auto.format = auto_format;
            auto.restart = auto_restart;
        }

        if diagnostics.is_empty() {
            Ok(MathBlock::new(
                expression.unwrap_or_else(MathExpr::empty),
                alignment,
                number,
                label,
                style,
                spacing,
                font_size,
                color,
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }

    pub(super) fn lower_inline_math(
        math: syntax::InlineMath,
        content_controls: &ContentControlContext<'_>,
    ) -> Result<InlineMath, Vec<Diagnostic>> {
        let origin = math.origin();
        let mut diagnostics = Vec::new();
        let mut display = false;
        let mut font_size: Option<FontSize> = None;
        let mut color: Option<RgbColor> = None;
        let mut expr_arg: Option<(String, SourceSpan)> = None;
        let mut seen = IndexMap::<String, ()>::new();

        for argument in math.call_arguments() {
            let argument_origin = argument.origin();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed math argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let Some(name_token) = argument.name() else {
                if seen.insert("expr".to_owned(), ()).is_some() {
                    diagnostics.push(Diagnostic::duplicate_math_argument("expr", argument_origin));
                    continue;
                }
                expr_arg =
                    Self::lower_math_string_arg(value, "expr", content_controls, &mut diagnostics);
                continue;
            };
            let name = name_token.text();
            let name_span = SourceSpan::from_range(name_token.text_range());
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_math_argument(name, name_span));
                continue;
            }
            match name {
                "expr" => {
                    expr_arg = Self::lower_math_string_arg(
                        value,
                        name,
                        content_controls,
                        &mut diagnostics,
                    );
                }
                "display" => {
                    if let Some(flag) =
                        Self::lower_math_bool_arg(value, name, content_controls, &mut diagnostics)
                    {
                        display = flag;
                    }
                }
                "size" => {
                    font_size = Self::lower_font_size(value, &mut diagnostics);
                }
                "color" => {
                    color = Self::lower_rgb_color(value, "color", false, &mut diagnostics);
                }
                _ => diagnostics.push(Diagnostic::unsupported_math_argument(name, name_span)),
            }
        }

        let expression = Self::resolve_math_expression(
            math.has_body(),
            math.content_token(),
            expr_arg,
            origin,
            &mut diagnostics,
        );

        if diagnostics.is_empty() {
            Ok(InlineMath::new(
                expression.unwrap_or_else(MathExpr::empty),
                display,
                font_size,
                color,
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }

    pub(super) fn lower_settings_math(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<MathSettings> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                "math",
                "a record of math settings (`font`, `break_binary`, `break_binary_sub`, `small_frac`, `display_defaults`, `left_margin`, `right_margin`, `default_alignment`, `wrap_indent`, `integral_limits`, `nary_limits`)",
                origin,
            ));
            return None;
        };
        let mut settings = MathSettings::default();
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed settings.math field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("math.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_settings_property(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed settings.math field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "font" => {
                    let Some(token) = value.scalar_token().filter(|token| {
                        !value.is_negative() && token.kind() == syntax::SyntaxKind::StringLiteral
                    }) else {
                        diagnostics.push(Diagnostic::invalid_settings_property(
                            &qualified,
                            "a non-empty font name string",
                            value.origin(),
                        ));
                        continue;
                    };
                    let span = SourceSpan::from_range(token.text_range());
                    match Self::decode_string_literal(token.text(), span) {
                        Ok((text, provenance)) if !text.trim().is_empty() => {
                            settings.font = Some(TextFragment::from_source(text, provenance, span));
                        }
                        Ok(_) => diagnostics.push(Diagnostic::invalid_settings_property(
                            &qualified,
                            "a non-empty font name string",
                            span,
                        )),
                        Err(err) => diagnostics.push(err),
                    }
                }
                "break_binary" => {
                    let parsed = Self::dot_variant_text(&value).and_then(|v| match v.as_str() {
                        "before" => Some(MathBreakBinary::Before),
                        "after" => Some(MathBreakBinary::After),
                        "repeat" => Some(MathBreakBinary::Repeat),
                        _ => None,
                    });
                    if parsed.is_none() {
                        diagnostics.push(Diagnostic::invalid_settings_property(
                            &qualified,
                            "`.before`, `.after`, or `.repeat`",
                            value.origin(),
                        ));
                    }
                    settings.break_binary = parsed;
                }
                "break_binary_sub" => {
                    let parsed = Self::dot_variant_text(&value).and_then(|v| match v.as_str() {
                        "minus_minus" => Some(MathBreakBinarySub::MinusMinus),
                        "minus_plus" => Some(MathBreakBinarySub::MinusPlus),
                        "plus_minus" => Some(MathBreakBinarySub::PlusMinus),
                        _ => None,
                    });
                    if parsed.is_none() {
                        diagnostics.push(Diagnostic::invalid_settings_property(
                            &qualified,
                            "`.minus_minus`, `.minus_plus`, or `.plus_minus`",
                            value.origin(),
                        ));
                    }
                    settings.break_binary_sub = parsed;
                }
                "small_frac" => {
                    settings.small_frac =
                        Self::lower_settings_boolean_value(value, &qualified, diagnostics);
                }
                "display_defaults" => {
                    settings.display_defaults =
                        Self::lower_settings_boolean_value(value, &qualified, diagnostics);
                }
                "left_margin" => {
                    settings.left_margin =
                        Self::lower_settings_non_negative_twips(value, &qualified, diagnostics);
                }
                "right_margin" => {
                    settings.right_margin =
                        Self::lower_settings_non_negative_twips(value, &qualified, diagnostics);
                }
                "wrap_indent" => {
                    settings.wrap_indent =
                        Self::lower_settings_non_negative_twips(value, &qualified, diagnostics);
                }
                "default_alignment" => {
                    let parsed = Self::dot_variant_text(&value).and_then(|v| match v.as_str() {
                        "center" => Some(MathAlignment::Center),
                        "center_group" => Some(MathAlignment::CenterGroup),
                        "left" => Some(MathAlignment::Left),
                        "right" => Some(MathAlignment::Right),
                        _ => None,
                    });
                    if parsed.is_none() {
                        diagnostics.push(Diagnostic::invalid_settings_property(
                            &qualified,
                            "`.center`, `.center_group`, `.left`, or `.right`",
                            value.origin(),
                        ));
                    }
                    settings.default_alignment = parsed;
                }
                "integral_limits" => {
                    settings.integral_limits =
                        Self::lower_math_limit_location(value, &qualified, diagnostics);
                }
                "nary_limits" => {
                    settings.nary_limits =
                        Self::lower_math_limit_location(value, &qualified, diagnostics);
                }
                _ => diagnostics.push(Diagnostic::unsupported_settings_property(
                    &qualified,
                    field_origin,
                )),
            }
        }
        Some(settings)
    }

    fn lower_math_limit_location(
        value: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<MathLimitLocation> {
        let parsed = Self::dot_variant_text(&value).and_then(|v| match v.as_str() {
            "sub_sup" => Some(MathLimitLocation::SubSup),
            "under_over" => Some(MathLimitLocation::UnderOver),
            _ => None,
        });
        if parsed.is_none() {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name,
                "`.sub_sup` or `.under_over`",
                value.origin(),
            ));
        }
        parsed
    }

    fn lower_settings_boolean_value(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        let origin = expression.origin();
        let value = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .as_ref()
            .and_then(|token| match token.text() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name,
                "`true` or `false`",
                origin,
            ));
        }
        value
    }

    fn lower_settings_non_negative_twips(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        const EXPECTED: &str =
            "a non-negative length in `pt`, `mm`, `cm`, or `in` up to 31680 twips";
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name, EXPECTED, origin,
            ));
            return None;
        }
        let Some(token) = expression
            .scalar_token()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
        else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        let Some((number, unit)) = Self::split_absolute_length(token.text()) else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        let Some((numerator, denominator)) = Self::parse_nonnegative_decimal(number) else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        let Some(twips) = Self::length_to_nonnegative_twips(numerator, denominator, unit) else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        if twips > 31_680 {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name, EXPECTED, origin,
            ));
            return None;
        }
        Some(Length::new(numerator, denominator, unit))
    }

    fn lower_math_string_arg(
        value: syntax::Expression,
        name: &str,
        content_controls: &ContentControlContext<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<(String, SourceSpan)> {
        let origin = value.origin();
        if let Some(evaluated) = content_controls.constructor_string(origin) {
            return Some((evaluated.to_owned(), origin));
        }
        let Some(token) = value.scalar_token().filter(|token| {
            !value.is_negative() && token.kind() == syntax::SyntaxKind::StringLiteral
        }) else {
            diagnostics.push(Diagnostic::invalid_math_argument(name, "a string", origin));
            return None;
        };
        let span = SourceSpan::from_range(token.text_range());
        match Self::decode_string_literal(token.text(), span) {
            Ok((text, _)) => Some((text, span)),
            Err(err) => {
                diagnostics.push(err);
                None
            }
        }
    }

    fn lower_math_bool_arg(
        value: syntax::Expression,
        name: &str,
        content_controls: &ContentControlContext<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        let origin = value.origin();
        if let Some(evaluated) = content_controls.constructor_bool(origin) {
            return Some(evaluated);
        }
        let parsed = (!value.is_negative())
            .then(|| value.scalar_token())
            .flatten()
            .as_ref()
            .and_then(|token| match token.text() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            });
        if parsed.is_none() {
            diagnostics.push(Diagnostic::invalid_math_argument(
                name,
                "`true` or `false`",
                origin,
            ));
        }
        parsed
    }

    fn resolve_math_expression(
        has_body: bool,
        content_token: Option<syntax::SyntaxToken>,
        expr_arg: Option<(String, SourceSpan)>,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<MathExpr> {
        if has_body && expr_arg.is_some() {
            diagnostics.push(Diagnostic::invalid_math_argument(
                "expr",
                "omitted when a verbatim math body is provided",
                origin,
            ));
            return None;
        }
        if let Some((source, span)) = expr_arg {
            return match LatexMathParser::parse(&source) {
                Ok(expr) => Some(expr),
                Err(err) => {
                    diagnostics.push(Diagnostic::invalid_math_expression(err.message(), span));
                    None
                }
            };
        }
        if !has_body {
            diagnostics.push(Diagnostic::missing_math_argument(
                "a math body or `expr` argument",
                origin,
            ));
            return None;
        }
        let Some(token) = content_token else {
            diagnostics.push(Diagnostic::invalid_math_expression(
                "math expression cannot be empty",
                origin,
            ));
            return None;
        };
        let token_range = token.text_range();
        let token_start = u32::from(token_range.start());
        match LatexMathParser::parse(token.text()) {
            Ok(expr) => Some(expr),
            Err(err) => {
                let err_start = token_start.saturating_add(err.start() as u32);
                let err_end = token_start.saturating_add(err.end() as u32);
                diagnostics.push(Diagnostic::invalid_math_expression(
                    err.message(),
                    SourceSpan::from_range(text_size::TextRange::new(
                        text_size::TextSize::new(err_start),
                        text_size::TextSize::new(err_end),
                    )),
                ));
                None
            }
        }
    }
}
