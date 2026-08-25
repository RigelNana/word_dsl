use super::*;

impl SurfaceDesugar {
    pub(super) fn lower_heading(heading: syntax::Heading) -> Result<Heading, Vec<Diagnostic>> {
        let origin = heading.origin();
        let syntax = if heading.is_markdown() {
            HeadingSyntaxOrigin::Markdown
        } else {
            HeadingSyntaxOrigin::Explicit
        };
        let Some(level_token) = heading.level_token() else {
            return Err(vec![Diagnostic::internal_invariant(
                "parsed heading has no level token",
                origin,
            )]);
        };
        let raw_level = level_token.text();
        let level_value = match syntax {
            HeadingSyntaxOrigin::Markdown => u8::try_from(raw_level.len()).ok(),
            HeadingSyntaxOrigin::Explicit => raw_level.parse::<u8>().ok(),
        };
        let Some(level) = level_value.and_then(OutlineLevel::new) else {
            return Err(vec![Diagnostic::invalid_heading_level(
                raw_level,
                SourceSpan::from_range(level_token.text_range()),
            )]);
        };
        let content = match heading.content() {
            Some(content) => Self::lower_inline_sequence(content)?,
            None => InlineSequence::new(),
        };
        Ok(Heading::new(level, content, origin, syntax))
    }
    pub(super) fn lower_list(list: syntax::ListBlock) -> Result<ListBlock, Vec<Diagnostic>> {
        let origin = list.origin();
        let syntax = if list.is_markdown() {
            ListSyntaxOrigin::Markdown
        } else {
            ListSyntaxOrigin::Explicit
        };
        let Some(kind_token) = list.kind_token() else {
            return Err(vec![Diagnostic::internal_invariant(
                "parsed list has no kind token",
                origin,
            )]);
        };
        let kind_span = SourceSpan::from_range(kind_token.text_range());
        let kind = match kind_token.text() {
            "-" | "unordered" => ListKind::Unordered,
            raw if syntax == ListSyntaxOrigin::Markdown
                && raw.bytes().all(|byte| byte.is_ascii_digit()) =>
            {
                ListKind::Ordered
            }
            "ordered" => ListKind::Ordered,
            raw => return Err(vec![Diagnostic::invalid_list_kind(raw, kind_span)]),
        };

        let start_token = list.start_token();
        let start = match (kind, start_token) {
            (ListKind::Unordered, Some(token)) => {
                return Err(vec![Diagnostic::invalid_unordered_list_start(
                    token.text(),
                    SourceSpan::from_range(token.text_range()),
                )]);
            }
            (ListKind::Unordered, None) | (ListKind::Ordered, None) => ListStart::ONE,
            (ListKind::Ordered, Some(token)) => {
                let raw = token.text();
                let value = raw.parse::<u32>().ok().and_then(ListStart::new);
                let Some(value) = value else {
                    return Err(vec![Diagnostic::invalid_list_start(
                        raw,
                        SourceSpan::from_range(token.text_range()),
                    )]);
                };
                value
            }
        };

        let mut items = Vec::new();
        let mut diagnostics = Vec::new();
        for item in list.items() {
            let content = match item.content() {
                Some(content) => match Self::lower_inline_sequence(content) {
                    Ok(content) => content,
                    Err(mut inline_diagnostics) => {
                        diagnostics.append(&mut inline_diagnostics);
                        continue;
                    }
                },
                None => InlineSequence::new(),
            };
            items.push(ListItem::new(content, item.origin()));
        }
        if diagnostics.is_empty() {
            Ok(ListBlock::new(kind, start, items, origin, syntax))
        } else {
            Err(diagnostics)
        }
    }
    pub(super) fn lower_explicit_paragraph(
        paragraph: syntax::Paragraph,
        style_names: &IndexMap<String, ParagraphStyleId>,
    ) -> Result<Paragraph, Vec<Diagnostic>> {
        let mut diagnostics = Vec::new();
        let style =
            Self::lower_paragraph_style_reference(&paragraph, style_names, &mut diagnostics);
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
                paragraph.origin(),
                ParagraphSyntaxOrigin::Explicit,
            ))
        } else {
            Err(diagnostics)
        }
    }
    pub(super) fn lower_paragraph_style_reference(
        paragraph: &syntax::Paragraph,
        style_names: &IndexMap<String, ParagraphStyleId>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphStyleId> {
        let mut style = None;
        let mut style_seen = false;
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
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed paragraph argument has no value",
                    argument_origin,
                ));
                continue;
            };
            if name != "style" {
                diagnostics.push(Diagnostic::invalid_style_property(
                    &format!("paragraph.{name}"),
                    "the supported paragraph argument `style`",
                    argument_origin,
                ));
                continue;
            }
            if style_seen {
                diagnostics.push(Diagnostic::duplicate_style_property(
                    "paragraph.style",
                    argument_origin,
                ));
                continue;
            }
            style_seen = true;
            let Some(reference) = Self::qualified_name(&value) else {
                diagnostics.push(Diagnostic::invalid_style_property(
                    "paragraph.style",
                    "a typed style reference such as `styles.body`",
                    value.origin(),
                ));
                continue;
            };
            let Some(style_name) = reference
                .strip_prefix("styles.")
                .or_else(|| reference.strip_prefix("word.styles."))
            else {
                diagnostics.push(Diagnostic::invalid_style_property(
                    "paragraph.style",
                    "a typed style reference such as `styles.body`",
                    value.origin(),
                ));
                continue;
            };
            if style_name == "normal" {
                style = None;
            } else if let Some(id) = style_names.get(style_name) {
                style = Some(*id);
            } else {
                diagnostics.push(Diagnostic::unknown_style(style_name, value.origin()));
            }
        }
        style
    }
    pub(super) fn lower_toc(toc: syntax::Toc) -> Result<TableOfContentsIntent, Vec<Diagnostic>> {
        const CONSTRUCTOR: &str = "word.toc";

        let origin = toc.origin();
        let mut levels = None;
        let mut include_page_numbers = None;
        let mut hyperlinks = None;
        let mut levels_seen = false;
        let mut include_page_numbers_seen = false;
        let mut hyperlinks_seen = false;
        let mut diagnostics = Vec::new();

        for argument in toc.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed field argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed field argument has no value",
                    argument_origin,
                ));
                continue;
            };
            match name {
                "levels" => {
                    if levels_seen {
                        diagnostics.push(Diagnostic::duplicate_field_argument(
                            CONSTRUCTOR,
                            name,
                            argument_origin,
                        ));
                        continue;
                    }
                    levels_seen = true;
                    match Self::lower_toc_levels(value) {
                        Ok(value) => levels = Some(value),
                        Err(diagnostic) => diagnostics.push(diagnostic),
                    }
                }
                "include_page_numbers" => {
                    if include_page_numbers_seen {
                        diagnostics.push(Diagnostic::duplicate_field_argument(
                            CONSTRUCTOR,
                            name,
                            argument_origin,
                        ));
                        continue;
                    }
                    include_page_numbers_seen = true;
                    match Self::lower_field_boolean(CONSTRUCTOR, name, value) {
                        Ok(value) => include_page_numbers = Some(value),
                        Err(diagnostic) => diagnostics.push(diagnostic),
                    }
                }
                "hyperlinks" => {
                    if hyperlinks_seen {
                        diagnostics.push(Diagnostic::duplicate_field_argument(
                            CONSTRUCTOR,
                            name,
                            argument_origin,
                        ));
                        continue;
                    }
                    hyperlinks_seen = true;
                    match Self::lower_field_boolean(CONSTRUCTOR, name, value) {
                        Ok(value) => hyperlinks = Some(value),
                        Err(diagnostic) => diagnostics.push(diagnostic),
                    }
                }
                _ => diagnostics.push(Diagnostic::unsupported_field_argument(
                    CONSTRUCTOR,
                    name,
                    argument_origin,
                )),
            }
        }

        if !levels_seen {
            diagnostics.push(Diagnostic::missing_field_argument(
                CONSTRUCTOR,
                "levels",
                origin,
            ));
        }
        if !include_page_numbers_seen {
            diagnostics.push(Diagnostic::missing_field_argument(
                CONSTRUCTOR,
                "include_page_numbers",
                origin,
            ));
        }
        if !hyperlinks_seen {
            diagnostics.push(Diagnostic::missing_field_argument(
                CONSTRUCTOR,
                "hyperlinks",
                origin,
            ));
        }

        if diagnostics.is_empty() {
            Ok(TableOfContentsIntent::new(
                levels.expect("validated field has levels"),
                include_page_numbers.expect("validated field has page-number option"),
                hyperlinks.expect("validated field has hyperlink option"),
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }
    pub(super) fn lower_toc_levels(
        expression: syntax::Expression,
    ) -> Result<TocLevelRange, Diagnostic> {
        const EXPECTED: &str = "an inclusive heading range from `1..=1` through `1..=9`";
        let origin = expression.origin();
        let Some(range) = expression.integer_range() else {
            return Err(Diagnostic::invalid_field_argument(
                "word.toc", "levels", EXPECTED, origin,
            ));
        };
        let Some((start, end)) = range.bounds() else {
            return Err(Diagnostic::internal_invariant(
                "parsed field range has no bounds",
                range.origin(),
            ));
        };
        let levels = start
            .text()
            .parse::<u8>()
            .ok()
            .zip(end.text().parse::<u8>().ok())
            .and_then(|(start, end)| TocLevelRange::new(start, end));
        levels.ok_or_else(|| {
            Diagnostic::invalid_field_argument("word.toc", "levels", EXPECTED, origin)
        })
    }
    pub(super) fn lower_field_boolean(
        constructor: &str,
        name: &str,
        expression: syntax::Expression,
    ) -> Result<bool, Diagnostic> {
        let origin = expression.origin();
        if expression.is_negative() {
            return Err(Diagnostic::invalid_field_argument(
                constructor,
                name,
                "`true` or `false`",
                origin,
            ));
        }
        match expression.scalar_token().as_ref().map(|token| token.text()) {
            Some("true") => Ok(true),
            Some("false") => Ok(false),
            _ => Err(Diagnostic::invalid_field_argument(
                constructor,
                name,
                "`true` or `false`",
                origin,
            )),
        }
    }
}
