use std::collections::BTreeSet;

use crate::code_highlight::{CodeHighlighter, CodeLanguage, CodeTheme};

use super::*;

impl SurfaceDesugar<'_> {
    pub(super) fn lower_code_block(
        code: syntax::CodeBlock,
        style_names: StyleNames<'_>,
        content_controls: &ContentControlContext<'_>,
    ) -> Result<Vec<Block>, Vec<Diagnostic>> {
        let origin = code.origin();
        let mut diagnostics = Vec::new();
        let mut lang: Option<String> = None;
        let mut source_arg: Option<(String, SourceSpan)> = None;
        let mut line_numbers = false;
        let mut start_line: usize = 1;
        let mut theme = CodeTheme::Light;
        let mut title: Option<String> = None;
        let mut font_family: Option<FontFamilyPlan> = None;
        let mut font_size = FontSize::from_half_points(18).expect("9pt is a valid font size");
        let mut tab_width: u8 = 4;
        let mut highlight_lines = BTreeSet::<usize>::new();
        let mut seen = IndexMap::<String, ()>::new();

        for argument in code.call_arguments() {
            let argument_origin = argument.origin();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed code argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let Some(name_token) = argument.name() else {
                if seen.insert("lang".to_owned(), ()).is_some() {
                    diagnostics.push(Diagnostic::duplicate_code_argument("lang", argument_origin));
                    continue;
                }
                if let Some((text, _)) =
                    Self::lower_code_string_arg(value, "lang", content_controls, &mut diagnostics)
                {
                    lang = Some(text);
                }
                continue;
            };
            let name = name_token.text();
            let name_span = SourceSpan::from_range(name_token.text_range());
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_code_argument(name, name_span));
                continue;
            }
            match name {
                "lang" => {
                    if let Some((text, _)) =
                        Self::lower_code_string_arg(value, name, content_controls, &mut diagnostics)
                    {
                        lang = Some(text);
                    }
                }
                "source" => {
                    source_arg = Self::lower_code_string_arg(
                        value,
                        name,
                        content_controls,
                        &mut diagnostics,
                    );
                }
                "line_numbers" => {
                    if let Some(flag) =
                        Self::lower_code_bool_arg(value, name, content_controls, &mut diagnostics)
                    {
                        line_numbers = flag;
                    }
                }
                "start_line" => {
                    let parsed = (!value.is_negative())
                        .then(|| value.scalar_token())
                        .flatten()
                        .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
                        .and_then(|token| token.text().parse::<usize>().ok())
                        .filter(|&value| value >= 1);
                    if let Some(parsed) = parsed {
                        start_line = parsed;
                    } else {
                        diagnostics.push(Diagnostic::invalid_code_argument(
                            name,
                            "a positive integer (`>= 1`)",
                            value.origin(),
                        ));
                    }
                }
                "theme" => {
                    let parsed = Self::dot_variant_text(&value).and_then(|v| match v.as_str() {
                        "light" => Some(CodeTheme::Light),
                        "mono" => Some(CodeTheme::Mono),
                        "dark" => Some(CodeTheme::Dark),
                        _ => None,
                    });
                    if let Some(parsed) = parsed {
                        theme = parsed;
                    } else {
                        diagnostics.push(Diagnostic::invalid_code_argument(
                            name,
                            "`.light`, `.mono`, or `.dark`",
                            value.origin(),
                        ));
                    }
                }
                "title" => {
                    if let Some((text, _)) =
                        Self::lower_code_string_arg(value, name, content_controls, &mut diagnostics)
                    {
                        title = Some(text);
                    }
                }
                "font" => {
                    let value_origin = value.origin();
                    let mut sub_diagnostics = Vec::new();
                    let parsed = Self::lower_style_font_family(
                        value,
                        style_names.has_theme,
                        &mut sub_diagnostics,
                    );
                    if sub_diagnostics.is_empty() {
                        font_family = parsed;
                    } else {
                        diagnostics.push(Diagnostic::invalid_code_argument(
                            name,
                            "a font family string or `{ ascii, high_ansi, east_asia, complex_script }` record",
                            value_origin,
                        ));
                    }
                }
                "size" => {
                    let value_origin = value.origin();
                    let mut sub_diagnostics = Vec::new();
                    let parsed = Self::lower_font_size(value, &mut sub_diagnostics);
                    if let Some(parsed) = parsed
                        && sub_diagnostics.is_empty()
                    {
                        font_size = parsed;
                    } else {
                        diagnostics.push(Diagnostic::invalid_code_argument(
                            name,
                            "a valid font size such as `9pt` or `.小五`",
                            value_origin,
                        ));
                    }
                }
                "tab_width" => {
                    let parsed = (!value.is_negative())
                        .then(|| value.scalar_token())
                        .flatten()
                        .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
                        .and_then(|token| token.text().parse::<u8>().ok())
                        .filter(|&width| (1..=8).contains(&width));
                    if let Some(parsed) = parsed {
                        tab_width = parsed;
                    } else {
                        diagnostics.push(Diagnostic::invalid_code_argument(
                            name,
                            "an integer from `1` through `8`",
                            value.origin(),
                        ));
                    }
                }
                "highlight_lines" => {
                    Self::lower_code_highlight_lines(value, &mut highlight_lines, &mut diagnostics);
                }
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_code_argument(
                        unsupported,
                        name_span,
                    ));
                }
            }
        }

        let has_body = code.has_body();
        let (raw_source, source_origin) = match (has_body, source_arg) {
            (true, Some((_, arg_span))) => {
                diagnostics.push(Diagnostic::invalid_code_argument(
                    "source",
                    "omitted when a verbatim `{ ... }` code body is provided",
                    arg_span,
                ));
                (String::new(), origin)
            }
            (false, None) => {
                diagnostics.push(Diagnostic::missing_code_argument(
                    "a `{ ... }` code body or a `source` string argument",
                    origin,
                ));
                (String::new(), origin)
            }
            (false, Some((text, span))) => (text, span),
            (true, None) => match code.content_token() {
                Some(token) => (
                    token.text().to_owned(),
                    SourceSpan::from_range(token.text_range()),
                ),
                None => (String::new(), origin),
            },
        };

        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }

        let font_family = font_family.unwrap_or_else(|| Self::default_code_font_family(origin));
        let language = CodeLanguage::from_name(lang.as_deref().unwrap_or("plain"));
        let palette = theme.palette();
        let lines = CodeHighlighter::dedent_and_split_lines(&raw_source, tab_width);
        let highlighted = CodeHighlighter::highlight_lines(language, &lines);

        // Clean Typst-style container: uniform 0.5pt hairline frame with airy padding and no loud accent bar.
        let borders = ParagraphBorders::new(
            Some(ParagraphBorder::new(
                BorderStyle::Single,
                BorderSize::new(4),
                BorderSpace::new(6),
                Some(ParagraphColor::Rgb(palette.frame_border())),
            )),
            Some(ParagraphBorder::new(
                BorderStyle::Single,
                BorderSize::new(4),
                BorderSpace::new(8),
                Some(ParagraphColor::Rgb(palette.frame_border())),
            )),
            Some(ParagraphBorder::new(
                BorderStyle::Single,
                BorderSize::new(4),
                BorderSpace::new(6),
                Some(ParagraphColor::Rgb(palette.frame_border())),
            )),
            Some(ParagraphBorder::new(
                BorderStyle::Single,
                BorderSize::new(4),
                BorderSpace::new(8),
                Some(ParagraphColor::Rgb(palette.frame_border())),
            )),
            None,
            None,
        );
        let zero_len = Length::new(0, 1, LengthUnit::Points);
        let zero_signed = SignedLength::new(false, zero_len);
        let indentation = ParagraphIndentation::new(
            Some(zero_signed),
            None,
            Some(zero_signed),
            None,
            Some(zero_len),
            None,
            None,
            None,
        );
        let typography = ParagraphTypography::new((
            Some(false),
            None,
            Some(HyphenationMode::None),
            Some(false),
            Some(false),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ));
        let line_spacing = LineSpacing::Multiple {
            numerator: 120,
            denominator: 100,
        };
        let outer_pad = Length::new(6, 1, LengthUnit::Points);
        let title_gap = Length::new(3, 1, LengthUnit::Points);

        let mut blocks = Vec::with_capacity(lines.len() + usize::from(title.is_some()));
        let has_title = title.is_some();

        if let Some(title_text) = title {
            let mut inlines = InlineSequence::new();
            let title_size =
                FontSize::from_half_points(font_size.half_points().saturating_sub(1).max(12))
                    .unwrap_or(font_size);
            inlines.push(Self::make_code_span_inline(
                title_text,
                font_family.clone(),
                title_size,
                palette.title(),
                false,
                false,
                origin,
            ));
            let format = ParagraphFormat::new(
                Some(ParagraphAlignment::Left),
                None,
                None,
                None,
                indentation,
                ParagraphSpacing::new(
                    Some(outer_pad),
                    None,
                    Some(title_gap),
                    None,
                    Some(line_spacing),
                ),
                ParagraphPagination::new(Some(true), Some(true), Some(true), None),
                typography,
                borders,
                Some(ParagraphShading::new(
                    Some(ParagraphColor::Rgb(palette.header_background())),
                    None,
                    ShadingPattern::Clear,
                )),
                Vec::new(),
            );
            blocks.push(Block::Paragraph(Paragraph::new(
                inlines,
                None,
                format,
                origin,
                ParagraphSyntaxOrigin::Explicit,
            )));
        }

        let max_line_number = start_line.saturating_add(lines.len().saturating_sub(1));
        let line_num_width = max_line_number.to_string().len().max(2);
        let keep_whole_block = lines.len() <= 12;

        for (idx, spans) in highlighted.into_iter().enumerate() {
            let line_number = start_line.saturating_add(idx);
            let is_first = idx == 0 && !has_title;
            let is_last = idx + 1 == lines.len();
            let is_highlighted = highlight_lines.contains(&line_number);

            let mut inlines = InlineSequence::new();
            if line_numbers {
                let gutter_text = format!("{line_number:>line_num_width$}  ");
                inlines.push(Self::make_code_span_inline(
                    gutter_text,
                    font_family.clone(),
                    font_size,
                    palette.gutter(),
                    false,
                    false,
                    source_origin,
                ));
            }

            if spans.is_empty() {
                if !line_numbers {
                    inlines.push(Self::make_code_span_inline(
                        " ".to_owned(),
                        font_family.clone(),
                        font_size,
                        palette
                            .token_style(crate::code_highlight::CodeTokenKind::Plain)
                            .0,
                        false,
                        false,
                        source_origin,
                    ));
                }
            } else {
                for span in spans {
                    let (color, bold, italic) = palette.token_style(span.kind());
                    inlines.push(Self::make_code_span_inline(
                        span.text().to_owned(),
                        font_family.clone(),
                        font_size,
                        color,
                        bold,
                        italic,
                        source_origin,
                    ));
                }
            }

            let keep_with_next = if is_last {
                None
            } else if keep_whole_block || idx == 0 {
                Some(true)
            } else {
                None
            };
            let bg = if is_highlighted {
                palette.highlight_background()
            } else {
                palette.background()
            };
            let format = ParagraphFormat::new(
                Some(ParagraphAlignment::Left),
                None,
                None,
                None,
                indentation,
                ParagraphSpacing::new(
                    Some(if is_first { outer_pad } else { zero_len }),
                    None,
                    Some(if is_last { outer_pad } else { zero_len }),
                    None,
                    Some(line_spacing),
                ),
                ParagraphPagination::new(keep_with_next, Some(true), Some(true), None),
                typography,
                borders,
                Some(ParagraphShading::new(
                    Some(ParagraphColor::Rgb(bg)),
                    None,
                    ShadingPattern::Clear,
                )),
                Vec::new(),
            );
            blocks.push(Block::Paragraph(Paragraph::new(
                inlines,
                None,
                format,
                source_origin,
                ParagraphSyntaxOrigin::Explicit,
            )));
        }

        Ok(blocks)
    }

    fn default_code_font_family(origin: SourceSpan) -> FontFamilyPlan {
        let mut mono_prov = TextProvenance::new();
        mono_prov.push(0, "Consolas".len(), origin);
        let mono = FontFamilyIntent::Literal(TextFragment::from_source(
            "Consolas".to_owned(),
            mono_prov,
            origin,
        ));
        let mut ea_prov = TextProvenance::new();
        ea_prov.push(0, "宋体".len(), origin);
        let ea = FontFamilyIntent::Literal(TextFragment::from_source(
            "宋体".to_owned(),
            ea_prov,
            origin,
        ));
        FontFamilyPlan::new((Some(mono.clone()), Some(mono.clone()), Some(ea), Some(mono)))
            .expect("default code font family has populated slots")
    }

    fn make_code_span_inline(
        text: String,
        family: FontFamilyPlan,
        size: FontSize,
        color: RgbColor,
        bold: bool,
        italic: bool,
        origin: SourceSpan,
    ) -> Inline {
        let mut provenance = TextProvenance::new();
        provenance.push(0, text.len(), origin);
        let mut content = InlineSequence::new();
        content.push(Inline::Text(TextFragment::from_source(
            text, provenance, origin,
        )));
        let font = FontProperties::new((
            Some(family),
            Some(size),
            bold.then_some(true),
            italic.then_some(true),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ));
        Inline::Span {
            style: None,
            properties: CharacterStyleProperties::new(font, Some(ColorIntent::Rgb(color))),
            content,
            origin,
        }
    }

    fn lower_code_string_arg(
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
            diagnostics.push(Diagnostic::invalid_code_argument(name, "a string", origin));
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

    fn lower_code_bool_arg(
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
            diagnostics.push(Diagnostic::invalid_code_argument(
                name,
                "`true` or `false`",
                origin,
            ));
        }
        parsed
    }

    fn lower_code_highlight_lines(
        expression: syntax::Expression,
        target: &mut BTreeSet<usize>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            diagnostics.push(Diagnostic::invalid_code_argument(
                "highlight_lines",
                "a list of positive line numbers such as `[2, 5]`",
                origin,
            ));
            return;
        };
        for item in list.items() {
            let parsed = (!item.is_negative())
                .then(|| item.scalar_token())
                .flatten()
                .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
                .and_then(|token| token.text().parse::<usize>().ok())
                .filter(|&line| line >= 1);
            if let Some(line) = parsed {
                target.insert(line);
            } else {
                diagnostics.push(Diagnostic::invalid_code_argument(
                    "highlight_lines",
                    "a list of positive line numbers (`>= 1`)",
                    item.origin(),
                ));
            }
        }
    }
}
