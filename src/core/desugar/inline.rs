use super::font::{FontDiagnosticTarget, FontPropertyAccumulator};
use super::*;

impl SurfaceDesugar<'_> {
    pub(super) fn decode_string_literal(
        raw: &str,
        origin: SourceSpan,
    ) -> Result<(String, TextProvenance), Diagnostic> {
        let content = &raw[1..raw.len() - 1];
        let mut text = String::new();
        let mut provenance = TextProvenance::new();
        let mut cursor = 0;
        while cursor < content.len() {
            let character = content[cursor..]
                .chars()
                .next()
                .expect("cursor is inside a non-empty string literal");
            if character != '\\' {
                let length = character.len_utf8();
                let output_start = text.len();
                text.push(character);
                provenance.push(
                    output_start,
                    length,
                    origin.byte_subspan(cursor + 1, length),
                );
                cursor += length;
                continue;
            }

            let escape_start = cursor;
            cursor += 1;
            let Some(escaped) = content[cursor..].chars().next() else {
                return Err(Diagnostic::invalid_string_escape(
                    "\\",
                    origin.byte_subspan(escape_start + 1, 1),
                ));
            };
            let decoded = match escaped {
                'n' => {
                    cursor += 1;
                    '\n'
                }
                'r' => {
                    cursor += 1;
                    '\r'
                }
                't' => {
                    cursor += 1;
                    '\t'
                }
                '\\' => {
                    cursor += 1;
                    '\\'
                }
                '"' => {
                    cursor += 1;
                    '"'
                }
                '\'' => {
                    cursor += 1;
                    '\''
                }
                'u' if content[cursor + 1..].starts_with('{') => {
                    let digits_start = cursor + 2;
                    let Some(relative_end) = content[digits_start..].find('}') else {
                        return Err(Diagnostic::invalid_string_escape(
                            &content[escape_start..],
                            origin.byte_subspan(escape_start + 1, content.len() - escape_start),
                        ));
                    };
                    let digits_end = digits_start + relative_end;
                    let digits = &content[digits_start..digits_end];
                    let Some(value) = (!digits.is_empty())
                        .then(|| u32::from_str_radix(digits, 16).ok())
                        .flatten()
                        .and_then(char::from_u32)
                    else {
                        return Err(Diagnostic::invalid_string_escape(
                            &content[escape_start..=digits_end],
                            origin.byte_subspan(escape_start + 1, digits_end + 1 - escape_start),
                        ));
                    };
                    cursor = digits_end + 1;
                    value
                }
                _ => {
                    let escape_length = 1 + escaped.len_utf8();
                    return Err(Diagnostic::invalid_string_escape(
                        &content[escape_start..escape_start + escape_length],
                        origin.byte_subspan(escape_start + 1, escape_length),
                    ));
                }
            };
            let source_length = cursor - escape_start;
            let output_start = text.len();
            text.push(decoded);
            provenance.push(
                output_start,
                decoded.len_utf8(),
                origin.byte_subspan(escape_start + 1, source_length),
            );
        }
        Ok((text, provenance))
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_prose_paragraph(
        paragraph: syntax::ProseParagraph,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<Paragraph, Vec<Diagnostic>> {
        let mut content = InlineSequence::new();
        let mut line_count = 0_u32;
        let mut escaped_line_count = 0_u32;
        let mut diagnostics = Vec::new();

        for line in paragraph.lines() {
            if line_count > 0 {
                content.push_generated_text(" ");
            }
            if line.is_escaped() {
                escaped_line_count += 1;
            }
            if let Some(line_content) = line.content() {
                match Self::lower_inline_sequence(
                    line_content,
                    style_names,
                    content_controls,
                    notes,
                    bookmarks,
                    comments,
                    revisions,
                    story,
                ) {
                    Ok(line_content) => {
                        for inline in line_content.into_items() {
                            content.push(inline);
                        }
                    }
                    Err(mut inline_diagnostics) => diagnostics.append(&mut inline_diagnostics),
                }
            }
            line_count += 1;
        }

        if diagnostics.is_empty() {
            Ok(Paragraph::new(
                content,
                content_controls.active_prose_style(),
                ParagraphFormat::default(),
                paragraph.origin(),
                ParagraphSyntaxOrigin::Prose {
                    line_count,
                    escaped_line_count,
                },
            ))
        } else {
            Err(diagnostics)
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_inline_sequence(
        sequence: syntax::InlineSequence,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<InlineSequence, Vec<Diagnostic>> {
        let mut content = InlineSequence::new();
        let mut diagnostics = Vec::new();
        for inline in sequence.items() {
            match inline {
                syntax::Inline::Text(text) => {
                    let origin = text.origin();
                    let mut value = String::new();
                    let mut provenance = TextProvenance::new();
                    for token in text.tokens() {
                        if token.kind() == syntax::SyntaxKind::Escape {
                            continue;
                        }
                        let output_start = value.len();
                        value.push_str(token.text());
                        provenance.push(
                            output_start,
                            token.text().len(),
                            SourceSpan::from_range(token.text_range()),
                        );
                    }
                    content.push(Inline::Text(TextFragment::from_source(
                        value, provenance, origin,
                    )));
                }
                syntax::Inline::Value(value) => {
                    let origin = value.origin();
                    if let Some(expanded) = content_controls.expanded_inline(origin) {
                        let (sequence, instance) = expanded.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        let lowered = Self::lower_inline_sequence(
                            sequence,
                            style_names.with_instance(instance),
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                        );
                        content_controls.replace_instance(previous);
                        match lowered {
                            Ok(sequence) => {
                                for inline in sequence.into_items() {
                                    content.push(inline);
                                }
                            }
                            Err(mut inline_diagnostics) => {
                                diagnostics.append(&mut inline_diagnostics);
                            }
                        }
                    } else {
                        let (text, provenance) = content_controls
                            .interpolation(origin)
                            .expect("front-end records every validated interpolation");
                        content.push(Inline::Text(TextFragment::from_source(
                            text.to_owned(),
                            provenance,
                            origin,
                        )));
                    }
                }
                syntax::Inline::Strong(span) => match span.content() {
                    Some(span_content) => {
                        match Self::lower_inline_sequence(
                            span_content,
                            style_names,
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                        ) {
                            Ok(span_content) => content.push(Inline::Strong {
                                content: span_content,
                                origin: span.origin(),
                            }),
                            Err(mut inline_diagnostics) => {
                                diagnostics.append(&mut inline_diagnostics);
                            }
                        }
                    }
                    None => content.push(Inline::Strong {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Emphasis(span) => match span.content() {
                    Some(span_content) => {
                        match Self::lower_inline_sequence(
                            span_content,
                            style_names,
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                        ) {
                            Ok(span_content) => content.push(Inline::Emphasis {
                                content: span_content,
                                origin: span.origin(),
                            }),
                            Err(mut inline_diagnostics) => {
                                diagnostics.append(&mut inline_diagnostics);
                            }
                        }
                    }
                    None => content.push(Inline::Emphasis {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Underline(span) => match span.content() {
                    Some(span_content) => {
                        match Self::lower_inline_sequence(
                            span_content,
                            style_names,
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                        ) {
                            Ok(span_content) => content.push(Inline::Underline {
                                content: span_content,
                                origin: span.origin(),
                            }),
                            Err(mut inline_diagnostics) => {
                                diagnostics.append(&mut inline_diagnostics);
                            }
                        }
                    }
                    None => content.push(Inline::Underline {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Superscript(span) => match span.content() {
                    Some(span_content) => {
                        match Self::lower_inline_sequence(
                            span_content,
                            style_names,
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                        ) {
                            Ok(span_content) => content.push(Inline::Superscript {
                                content: span_content,
                                origin: span.origin(),
                            }),
                            Err(mut inline_diagnostics) => {
                                diagnostics.append(&mut inline_diagnostics);
                            }
                        }
                    }
                    None => content.push(Inline::Superscript {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Subscript(span) => match span.content() {
                    Some(span_content) => {
                        match Self::lower_inline_sequence(
                            span_content,
                            style_names,
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                        ) {
                            Ok(span_content) => content.push(Inline::Subscript {
                                content: span_content,
                                origin: span.origin(),
                            }),
                            Err(mut inline_diagnostics) => {
                                diagnostics.append(&mut inline_diagnostics);
                            }
                        }
                    }
                    None => content.push(Inline::Subscript {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Strikethrough(span) => match span.content() {
                    Some(span_content) => {
                        match Self::lower_inline_sequence(
                            span_content,
                            style_names,
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                        ) {
                            Ok(span_content) => content.push(Inline::Strikethrough {
                                content: span_content,
                                origin: span.origin(),
                            }),
                            Err(mut inline_diagnostics) => {
                                diagnostics.append(&mut inline_diagnostics);
                            }
                        }
                    }
                    None => content.push(Inline::Strikethrough {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Field(field) => {
                    match Self::lower_inline_field(field, style_names) {
                        Ok(field) => content.push(Inline::Field(field)),
                        Err(field_diagnostics) => diagnostics.extend(field_diagnostics),
                    }
                }
                syntax::Inline::Span(span) => {
                    match Self::lower_span(
                        span,
                        style_names,
                        content_controls,
                        notes,
                        bookmarks,
                        comments,
                        revisions,
                        story,
                    ) {
                        Ok((style, properties, span_content, span_origin)) => {
                            content.push(Inline::Span {
                                style,
                                properties,
                                content: span_content,
                                origin: span_origin,
                            });
                        }
                        Err(mut span_diagnostics) => diagnostics.append(&mut span_diagnostics),
                    }
                }
                syntax::Inline::Bookmark(bookmark) => {
                    match Self::lower_bookmark(
                        bookmark,
                        style_names,
                        content_controls,
                        notes,
                        bookmarks,
                        comments,
                        revisions,
                        story,
                    ) {
                        Ok(bookmark) => content.push(Inline::Bookmark(bookmark)),
                        Err(mut bookmark_diagnostics) => {
                            diagnostics.append(&mut bookmark_diagnostics);
                        }
                    }
                }
                syntax::Inline::Comment(comment) => {
                    match Self::lower_comment(
                        comment,
                        style_names,
                        content_controls,
                        notes,
                        bookmarks,
                        comments,
                        revisions,
                        story,
                    ) {
                        Ok(comment) => content.push(Inline::Comment(comment)),
                        Err(mut comment_diagnostics) => {
                            diagnostics.append(&mut comment_diagnostics);
                        }
                    }
                }
                syntax::Inline::Revision(revision) => {
                    match Self::lower_revision(
                        revision,
                        style_names,
                        content_controls,
                        notes,
                        bookmarks,
                        comments,
                        revisions,
                        story,
                    ) {
                        Ok(revision) => content.push(Inline::Revision(revision)),
                        Err(mut revision_diagnostics) => {
                            diagnostics.append(&mut revision_diagnostics);
                        }
                    }
                }
                syntax::Inline::Note(note) => {
                    match Self::lower_note(
                        note,
                        style_names,
                        content_controls,
                        notes,
                        bookmarks,
                        comments,
                        revisions,
                        story,
                    ) {
                        Ok(reference) => content.push(Inline::NoteReference(reference)),
                        Err(mut note_diagnostics) => diagnostics.append(&mut note_diagnostics),
                    }
                }
                syntax::Inline::ContentControl(control) => {
                    match Self::lower_inline_content_control(
                        control,
                        style_names,
                        content_controls,
                        notes,
                        bookmarks,
                        comments,
                        revisions,
                        story,
                    ) {
                        Ok(control) => content.push(Inline::ContentControl(control)),
                        Err(mut control_diagnostics) => {
                            diagnostics.append(&mut control_diagnostics);
                        }
                    }
                }
                syntax::Inline::Break(inline_break) => match Self::lower_inline_break(inline_break)
                {
                    Ok((kind, origin)) => content.push(Inline::Break { kind, origin }),
                    Err(mut break_diagnostics) => diagnostics.append(&mut break_diagnostics),
                },
                syntax::Inline::Tab(inline_tab) => match Self::lower_inline_tab(inline_tab) {
                    Ok(origin) => content.push(Inline::Tab { origin }),
                    Err(mut tab_diagnostics) => diagnostics.append(&mut tab_diagnostics),
                },
                syntax::Inline::Symbol(inline_symbol) => {
                    match Self::lower_inline_symbol(inline_symbol) {
                        Ok(symbol) => content.push(Inline::Symbol(symbol)),
                        Err(mut symbol_diagnostics) => diagnostics.append(&mut symbol_diagnostics),
                    }
                }
                syntax::Inline::Link(link) => {
                    match Self::lower_link(
                        link,
                        style_names,
                        content_controls,
                        notes,
                        bookmarks,
                        comments,
                        revisions,
                        story,
                    ) {
                        Ok(link) => content.push(Inline::Link(link)),
                        Err(mut link_diagnostics) => diagnostics.append(&mut link_diagnostics),
                    }
                }
                syntax::Inline::Image(image) => match Self::lower_inline_image(image) {
                    Ok(image) => content.push(Inline::Image(image)),
                    Err(mut image_diagnostics) => diagnostics.append(&mut image_diagnostics),
                },
                syntax::Inline::Math(math) => {
                    match Self::lower_inline_math(math, content_controls) {
                        Ok(math) => content.push(Inline::Math(math)),
                        Err(mut math_diagnostics) => diagnostics.append(&mut math_diagnostics),
                    }
                }
                syntax::Inline::Cite(cite) => match Self::lower_cite(cite, content_controls) {
                    Ok(cite) => content.push(Inline::Cite(cite)),
                    Err(mut cite_diagnostics) => diagnostics.append(&mut cite_diagnostics),
                },
            }
        }
        if diagnostics.is_empty() {
            Ok(content)
        } else {
            Err(diagnostics)
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn lower_span(
        span: syntax::Span,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<
        (
            Option<CharacterStyleId>,
            CharacterStyleProperties,
            InlineSequence,
            SourceSpan,
        ),
        Vec<Diagnostic>,
    > {
        let mut diagnostics = Vec::new();
        let origin = span.origin();
        let mut style = None;
        let mut font = FontPropertyAccumulator::default();
        let mut color = None;
        let mut style_seen = false;
        let mut font_seen = false;
        let mut color_seen = false;
        for argument in span.call_arguments() {
            let argument_origin = argument.origin();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed span argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let Some(name_token) = argument.name() else {
                if style_seen {
                    diagnostics.push(Diagnostic::duplicate_span_argument(
                        "style",
                        argument_origin,
                    ));
                    continue;
                }
                style_seen = true;
                style = Self::lower_span_style_reference(value, style_names, &mut diagnostics);
                continue;
            };
            let name = name_token.text();
            if FontPropertyAccumulator::is_field_name(name) {
                font.apply_field(
                    name,
                    value,
                    argument_origin,
                    "",
                    style_names.has_theme,
                    FontDiagnosticTarget::Span,
                    &mut diagnostics,
                );
                continue;
            }
            match name {
                "style" => {
                    if style_seen {
                        diagnostics
                            .push(Diagnostic::duplicate_span_argument(name, argument_origin));
                        continue;
                    }
                    style_seen = true;
                    style = Self::lower_span_style_reference(value, style_names, &mut diagnostics);
                }
                "font" => {
                    if font_seen {
                        diagnostics
                            .push(Diagnostic::duplicate_span_argument(name, argument_origin));
                        continue;
                    }
                    font_seen = true;
                    font.apply_record(
                        value,
                        style_names.has_theme,
                        FontDiagnosticTarget::Span,
                        &mut diagnostics,
                    );
                }
                "color" => {
                    if color_seen {
                        diagnostics
                            .push(Diagnostic::duplicate_span_argument(name, argument_origin));
                        continue;
                    }
                    color_seen = true;
                    color = Self::lower_style_color(value, style_names.has_theme, &mut diagnostics);
                }
                unsupported => diagnostics.push(Diagnostic::unsupported_span_argument(
                    unsupported,
                    argument_origin,
                )),
            }
        }
        let has_font_field = font.has_any_field();
        let font = font.finish(origin, &mut diagnostics);
        if !style_seen && !font_seen && !color_seen && !has_font_field {
            diagnostics.push(Diagnostic::missing_span_formatting_argument(origin));
        }

        let content = match span.content() {
            Some(content) => match Self::lower_inline_sequence(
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
                Err(mut content_diagnostics) => {
                    diagnostics.append(&mut content_diagnostics);
                    InlineSequence::new()
                }
            },
            None => InlineSequence::new(),
        };
        if content.is_empty() {
            diagnostics.push(Diagnostic::empty_span(origin));
        }

        if diagnostics.is_empty() {
            Ok((
                style,
                CharacterStyleProperties::new(font, color),
                content,
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }
    fn lower_span_style_reference(
        value: syntax::Expression,
        style_names: StyleNames<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<CharacterStyleId> {
        let origin = value.origin();
        let Some(reference) = Self::qualified_name(&value) else {
            diagnostics.push(Diagnostic::invalid_span_argument(
                "style",
                "a typed character style reference such as `styles.code`",
                origin,
            ));
            return None;
        };
        match style_names.resolve_character_style(&reference, origin, diagnostics) {
            Ok(id) => id,
            Err(()) => {
                diagnostics.push(Diagnostic::invalid_span_argument(
                    "style",
                    "a typed character style reference such as `styles.code`",
                    origin,
                ));
                None
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_revision(
        revision: syntax::Revision,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<RevisionRange, Vec<Diagnostic>> {
        let origin = revision.origin();
        let mut diagnostics = Vec::new();
        let kind = match revision.kind_token().as_ref().map(|token| token.text()) {
            Some("ins") => Some(RevisionKind::Insert),
            Some("del") => Some(RevisionKind::Delete),
            _ => {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed revision has no `@ins` or `@del` kind",
                    origin,
                ));
                None
            }
        };
        let mut author = None;
        let mut date = None;
        let mut author_seen = false;
        let mut date_seen = false;

        for argument in revision.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed revision argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let seen = match name {
                "author" => &mut author_seen,
                "date" => &mut date_seen,
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_revision_argument(
                        unsupported,
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
            };
            if *seen {
                diagnostics.push(Diagnostic::duplicate_revision_argument(
                    name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
                continue;
            }
            *seen = true;
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed revision argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let Some(token) = value.scalar_token().filter(|token| {
                !value.is_negative() && token.kind() == syntax::SyntaxKind::StringLiteral
            }) else {
                diagnostics.push(Diagnostic::invalid_revision_argument(
                    name,
                    if name == "author" {
                        "a non-empty string"
                    } else {
                        "an RFC 3339 timestamp string"
                    },
                    value.origin(),
                ));
                continue;
            };
            let value_origin = SourceSpan::from_range(token.text_range());
            let (text, provenance) = match Self::decode_string_literal(token.text(), value_origin) {
                Ok(value) => value,
                Err(error) => {
                    diagnostics.push(error);
                    continue;
                }
            };
            if name == "author" {
                if text.is_empty() {
                    diagnostics.push(Diagnostic::invalid_revision_argument(
                        name,
                        "a non-empty string",
                        value_origin,
                    ));
                } else {
                    author = Some(TextFragment::from_source(text, provenance, value_origin));
                }
            } else if time::OffsetDateTime::parse(
                &text,
                &time::format_description::well_known::Rfc3339,
            )
            .is_err()
            {
                diagnostics.push(Diagnostic::invalid_revision_argument(
                    name,
                    "an RFC 3339 timestamp string",
                    value_origin,
                ));
            } else {
                date = Some(TextFragment::from_source(text, provenance, value_origin));
            }
        }

        if !author_seen {
            diagnostics.push(Diagnostic::missing_revision_argument("author", origin));
        }
        let story_name = match story {
            ContentStory::Main => None,
            ContentStory::HeaderFooter => Some("headers or footers"),
            ContentStory::Note => Some("notes"),
            ContentStory::CommentAnchor | ContentStory::CommentBody => Some("comments"),
            ContentStory::TextBox => Some("text boxes"),
        };
        if let Some(story_name) = story_name {
            diagnostics.push(Diagnostic::revision_in_unsupported_story(
                story_name, origin,
            ));
        }

        let content = match revision.content() {
            Some(content) if content.items().next().is_some() => {
                let diagnostics_before_content = diagnostics.len();
                Self::validate_revision_content(&content, &mut diagnostics);
                if diagnostics.len() == diagnostics_before_content {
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
                } else {
                    InlineSequence::new()
                }
            }
            _ => {
                diagnostics.push(Diagnostic::empty_revision(origin));
                InlineSequence::new()
            }
        };

        if diagnostics.is_empty() {
            let id = revisions.register(Revision::new(
                kind.expect("validated revision has a kind"),
                author.expect("validated revision has an author"),
                date,
                origin,
            ));
            Ok(RevisionRange::new(id, content, origin))
        } else {
            Err(diagnostics)
        }
    }

    fn validate_revision_content(
        content: &syntax::InlineSequence,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for inline in content.items() {
            match inline {
                syntax::Inline::Text(_)
                | syntax::Inline::Value(_)
                | syntax::Inline::Break(_)
                | syntax::Inline::Tab(_)
                | syntax::Inline::Symbol(_)
                | syntax::Inline::Math(_) => {}
                syntax::Inline::Strong(span)
                | syntax::Inline::Emphasis(span)
                | syntax::Inline::Underline(span)
                | syntax::Inline::Superscript(span)
                | syntax::Inline::Subscript(span)
                | syntax::Inline::Strikethrough(span) => {
                    if let Some(content) = span.content() {
                        Self::validate_revision_content(&content, diagnostics);
                    }
                }
                syntax::Inline::Span(span) => {
                    if let Some(content) = span.content() {
                        Self::validate_revision_content(&content, diagnostics);
                    }
                }
                syntax::Inline::Revision(revision) => {
                    diagnostics.push(Diagnostic::nested_revision(revision.origin()));
                }
                syntax::Inline::Field(field) => diagnostics.push(
                    Diagnostic::unsupported_revision_content("fields", field.origin()),
                ),
                syntax::Inline::Bookmark(bookmark) => diagnostics.push(
                    Diagnostic::unsupported_revision_content("bookmarks", bookmark.origin()),
                ),
                syntax::Inline::Comment(comment) => diagnostics.push(
                    Diagnostic::unsupported_revision_content("comments", comment.origin()),
                ),
                syntax::Inline::Note(note) => diagnostics.push(
                    Diagnostic::unsupported_revision_content("notes", note.origin()),
                ),
                syntax::Inline::ContentControl(control) => diagnostics.push(
                    Diagnostic::unsupported_revision_content("content controls", control.origin()),
                ),
                syntax::Inline::Link(link) => diagnostics.push(
                    Diagnostic::unsupported_revision_content("links", link.origin()),
                ),
                syntax::Inline::Image(image) => diagnostics.push(
                    Diagnostic::unsupported_revision_content("images", image.origin()),
                ),
                syntax::Inline::Cite(cite) => diagnostics.push(
                    Diagnostic::unsupported_revision_content("citations", cite.origin()),
                ),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_bookmark(
        bookmark: syntax::Bookmark,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<Bookmark, Vec<Diagnostic>> {
        let origin = bookmark.origin();
        let mut name = None;
        let mut name_seen = false;
        let mut diagnostics = Vec::new();
        for argument in bookmark.call_arguments() {
            let argument_origin = argument.origin();
            let span = if let Some(name_token) = argument.name() {
                let argument_name = name_token.text();
                if argument_name != "name" {
                    diagnostics.push(Diagnostic::unsupported_bookmark_argument(
                        argument_name,
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
                SourceSpan::from_range(name_token.text_range())
            } else {
                argument_origin
            };
            if name_seen {
                diagnostics.push(Diagnostic::duplicate_bookmark_argument("name", span));
                continue;
            }
            name_seen = true;
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed bookmark argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let Some(token) = value.scalar_token().filter(|token| {
                !value.is_negative() && token.kind() == syntax::SyntaxKind::StringLiteral
            }) else {
                diagnostics.push(Diagnostic::invalid_bookmark_argument(
                    "name",
                    "a non-empty string",
                    value.origin(),
                ));
                continue;
            };
            let name_origin = SourceSpan::from_range(token.text_range());
            match Self::decode_string_literal(token.text(), name_origin) {
                Ok((value, _)) if !value.is_empty() => {
                    name = Some(BookmarkName::new(value, name_origin));
                }
                Ok(_) => diagnostics.push(Diagnostic::invalid_bookmark_argument(
                    "name",
                    "a non-empty string",
                    value.origin(),
                )),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if !name_seen {
            diagnostics.push(Diagnostic::missing_bookmark_argument(origin));
        }

        let story_allowed = match story {
            ContentStory::Main | ContentStory::HeaderFooter | ContentStory::CommentAnchor => true,
            ContentStory::Note => {
                diagnostics.push(Diagnostic::bookmark_in_unsupported_story("notes", origin));
                false
            }
            ContentStory::CommentBody => {
                diagnostics.push(Diagnostic::bookmark_in_unsupported_story(
                    "comments", origin,
                ));
                false
            }
            ContentStory::TextBox => {
                diagnostics.push(Diagnostic::bookmark_in_unsupported_story(
                    "text boxes",
                    origin,
                ));
                false
            }
        };
        let id = if story_allowed {
            name.take().and_then(|name| {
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
            })
        } else {
            None
        };

        let content = match bookmark.content() {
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
                    Err(mut content_diagnostics) => {
                        diagnostics.append(&mut content_diagnostics);
                        InlineSequence::new()
                    }
                }
            }
            None => InlineSequence::new(),
        };
        if content.is_empty() {
            diagnostics.push(Diagnostic::empty_bookmark(origin));
        }
        let Some(id) = id else {
            return Err(diagnostics);
        };
        if diagnostics.is_empty() {
            Ok(Bookmark::new(id, content, origin))
        } else {
            Err(diagnostics)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_comment(
        comment: syntax::Comment,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<CommentRange, Vec<Diagnostic>> {
        let origin = comment.origin();
        match story {
            ContentStory::Main => {}
            ContentStory::HeaderFooter => {
                return Err(vec![Diagnostic::comment_in_unsupported_story(
                    "headers or footers",
                    origin,
                )]);
            }
            ContentStory::Note => {
                return Err(vec![Diagnostic::comment_in_unsupported_story(
                    "notes", origin,
                )]);
            }
            ContentStory::CommentAnchor | ContentStory::CommentBody => {
                return Err(vec![Diagnostic::nested_comment(origin)]);
            }
            ContentStory::TextBox => {
                return Err(vec![Diagnostic::comment_in_unsupported_story(
                    "text boxes",
                    origin,
                )]);
            }
        }

        let mut author = None;
        let mut initials = None;
        let mut author_seen = false;
        let mut initials_seen = false;
        let mut diagnostics = Vec::new();
        for argument in comment.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed comment argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let seen = match name {
                "author" => &mut author_seen,
                "initials" => &mut initials_seen,
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_comment_argument(
                        unsupported,
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
            };
            if *seen {
                diagnostics.push(Diagnostic::duplicate_comment_argument(
                    name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
                continue;
            }
            *seen = true;
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed comment argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let Some(token) = value.scalar_token().filter(|token| {
                !value.is_negative() && token.kind() == syntax::SyntaxKind::StringLiteral
            }) else {
                diagnostics.push(Diagnostic::invalid_comment_argument(
                    name,
                    "a non-empty string",
                    value.origin(),
                ));
                continue;
            };
            let value_origin = SourceSpan::from_range(token.text_range());
            match Self::decode_string_literal(token.text(), value_origin) {
                Ok((value, provenance)) if !value.is_empty() => {
                    let value = TextFragment::from_source(value, provenance, value_origin);
                    match name {
                        "author" => author = Some(value),
                        "initials" => initials = Some(value),
                        _ => unreachable!("supported comment arguments are exhaustive"),
                    }
                }
                Ok(_) => diagnostics.push(Diagnostic::invalid_comment_argument(
                    name,
                    "a non-empty string",
                    value.origin(),
                )),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if !author_seen {
            diagnostics.push(Diagnostic::missing_comment_argument("author", origin));
        }

        let mut anchor_lowering_succeeded = true;
        let anchor = match comment.content() {
            Some(content) => match Self::lower_inline_sequence(
                content,
                style_names,
                content_controls,
                notes,
                bookmarks,
                comments,
                revisions,
                ContentStory::CommentAnchor,
            ) {
                Ok(content) => content,
                Err(mut content_diagnostics) => {
                    anchor_lowering_succeeded = false;
                    diagnostics.append(&mut content_diagnostics);
                    InlineSequence::new()
                }
            },
            None => InlineSequence::new(),
        };
        if anchor_lowering_succeeded && anchor.is_empty() {
            diagnostics.push(Diagnostic::empty_comment_anchor(origin));
        }

        let diagnostics_before_body = diagnostics.len();
        let previous_nesting = content_controls.replace_list_nesting(None);
        let previous_prose = content_controls.replace_prose_style(None);
        let blocks = Self::lower_blocks(
            comment.blocks(),
            style_names,
            content_controls,
            InlineCatalogs::new(notes, bookmarks, comments, revisions),
            ContentStory::CommentBody,
            &mut diagnostics,
        );
        content_controls.replace_prose_style(previous_prose);
        content_controls.replace_list_nesting(previous_nesting);
        if blocks.is_empty() && diagnostics.len() == diagnostics_before_body {
            diagnostics.push(Diagnostic::empty_comment_body(origin));
        }

        let Some(author) = author else {
            return Err(diagnostics);
        };
        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }
        let id = comments.register(Comment::new(
            CommentAuthor::new(author, initials),
            blocks,
            origin,
        ));
        Ok(CommentRange::new(id, anchor, origin))
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_note(
        note: syntax::Note,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<NoteReference, Vec<Diagnostic>> {
        let origin = note.origin();
        match story {
            ContentStory::Main => {}
            ContentStory::HeaderFooter => {
                return Err(vec![Diagnostic::note_in_unsupported_story(
                    "headers or footers",
                    origin,
                )]);
            }
            ContentStory::Note => return Err(vec![Diagnostic::nested_note(origin)]),
            ContentStory::CommentAnchor | ContentStory::CommentBody => {
                return Err(vec![Diagnostic::note_in_unsupported_story(
                    "comments", origin,
                )]);
            }
            ContentStory::TextBox => {
                return Err(vec![Diagnostic::note_in_unsupported_story(
                    "text boxes",
                    origin,
                )]);
            }
        }

        let mut diagnostics = Vec::new();
        let kind = match note.kind_token().as_ref().map(|token| token.text()) {
            Some("footnote") => Some(NoteKind::Footnote),
            Some("endnote") => Some(NoteKind::Endnote),
            _ => {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed note has no `@footnote` or `@endnote` kind",
                    origin,
                ));
                None
            }
        };
        for argument in note.arguments() {
            let argument_origin = argument.origin();
            let name = argument
                .name()
                .map_or_else(|| "<unnamed>".to_owned(), |token| token.text().to_owned());
            diagnostics.push(Diagnostic::unsupported_note_argument(
                &name,
                argument_origin,
            ));
        }

        let previous_nesting = content_controls.replace_list_nesting(None);
        let previous_prose = content_controls.replace_prose_style(None);
        let blocks = Self::lower_blocks(
            note.blocks(),
            style_names,
            content_controls,
            InlineCatalogs::new(notes, bookmarks, comments, revisions),
            ContentStory::Note,
            &mut diagnostics,
        );
        content_controls.replace_prose_style(previous_prose);
        content_controls.replace_list_nesting(previous_nesting);
        if blocks.is_empty() {
            diagnostics.push(Diagnostic::empty_note(origin));
        }
        let Some(kind) = kind else {
            return Err(diagnostics);
        };
        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }
        let id = notes.register(Note::new(kind, blocks, origin));
        Ok(NoteReference::new(id, origin))
    }

    pub(super) fn lower_inline_field(
        field: syntax::FieldInterpolation,
        style_names: StyleNames<'_>,
    ) -> Result<InlineFieldIntent, Vec<Diagnostic>> {
        let origin = field.origin();
        let Some(call) = field.call() else {
            return Err(vec![Diagnostic::internal_invariant(
                "parsed field interpolation has no call",
                origin,
            )]);
        };
        let mut identifiers = call.identifiers();
        let Some(namespace) = identifiers.next() else {
            return Err(vec![Diagnostic::internal_invariant(
                "parsed field call has no namespace",
                origin,
            )]);
        };
        let Some(method) = identifiers.next() else {
            return Err(vec![Diagnostic::internal_invariant(
                "parsed field call has no method",
                origin,
            )]);
        };
        let call_name = format!("{}.{}", namespace.text(), method.text());
        let reference_kind = match call_name.as_str() {
            "word.page" => {
                if let Some(argument) = call.call_arguments().next() {
                    let name = argument
                        .name()
                        .map_or_else(|| "<unnamed>".to_owned(), |token| token.text().to_owned());
                    return Err(vec![Diagnostic::unsupported_field_argument(
                        &call_name,
                        &name,
                        argument.origin(),
                    )]);
                }
                return Ok(InlineFieldIntent::new(InlineFieldKind::PageNumber, origin));
            }
            "word.pages" => {
                if let Some(argument) = call.call_arguments().next() {
                    let name = argument
                        .name()
                        .map_or_else(|| "<unnamed>".to_owned(), |token| token.text().to_owned());
                    return Err(vec![Diagnostic::unsupported_field_argument(
                        &call_name,
                        &name,
                        argument.origin(),
                    )]);
                }
                return Ok(InlineFieldIntent::new(InlineFieldKind::PageCount, origin));
            }
            "word.style_ref" => {
                return Self::lower_style_ref_field(&call, style_names, origin);
            }
            "word.seq" => {
                return Self::lower_seq_field(&call, origin);
            }
            "word.ref" => false,
            "word.page_ref" => true,
            _ => {
                return Err(vec![Diagnostic::unsupported_field_call(&call_name, origin)]);
            }
        };

        let mut name = None;
        let mut name_seen = false;
        let mut mode = ReferenceMode::Text;
        let mut mode_seen = false;
        let mut suppress_non_delimiters = false;
        let mut suppress_seen = false;
        let mut suppress_span = origin;
        let mut hyperlink = true;
        let mut hyperlink_seen = false;
        let mut diagnostics = Vec::new();
        for argument in call.call_arguments() {
            let argument_origin = argument.origin();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed field argument has no value",
                    argument_origin,
                ));
                continue;
            };
            if let Some(name_token) = argument.name() {
                let argument_name = name_token.text();
                let arg_span = SourceSpan::from_range(name_token.text_range());
                match argument_name {
                    "name" => {
                        if name_seen {
                            diagnostics.push(Diagnostic::duplicate_field_argument(
                                &call_name, "name", arg_span,
                            ));
                            continue;
                        }
                        name_seen = true;
                        Self::lower_bookmark_ref_name(
                            &call_name,
                            value,
                            &mut name,
                            &mut diagnostics,
                        );
                    }
                    "mode" if !reference_kind => {
                        if mode_seen {
                            diagnostics.push(Diagnostic::duplicate_field_argument(
                                &call_name, "mode", arg_span,
                            ));
                            continue;
                        }
                        mode_seen = true;
                        let parsed = Self::dot_variant_text(&value)
                            .and_then(|v| ReferenceMode::from_variant(&v));
                        if let Some(m) = parsed {
                            mode = m;
                        } else {
                            diagnostics.push(Diagnostic::invalid_field_argument(
                                &call_name,
                                "mode",
                                "`.text`, `.number`, `.number_no_context`, or `.number_full`",
                                value.origin(),
                            ));
                        }
                    }
                    "suppress_non_delimiters" if !reference_kind => {
                        if suppress_seen {
                            diagnostics.push(Diagnostic::duplicate_field_argument(
                                &call_name,
                                "suppress_non_delimiters",
                                arg_span,
                            ));
                            continue;
                        }
                        suppress_seen = true;
                        suppress_span = value.origin();
                        let parsed = (!value.is_negative())
                            .then(|| value.scalar_token())
                            .flatten()
                            .as_ref()
                            .and_then(|t| match t.text() {
                                "true" => Some(true),
                                "false" => Some(false),
                                _ => None,
                            });
                        if let Some(flag) = parsed {
                            suppress_non_delimiters = flag;
                        } else {
                            diagnostics.push(Diagnostic::invalid_field_argument(
                                &call_name,
                                "suppress_non_delimiters",
                                "`true` or `false`",
                                value.origin(),
                            ));
                        }
                    }
                    "hyperlink" if !reference_kind => {
                        if hyperlink_seen {
                            diagnostics.push(Diagnostic::duplicate_field_argument(
                                &call_name,
                                "hyperlink",
                                arg_span,
                            ));
                            continue;
                        }
                        hyperlink_seen = true;
                        let parsed = (!value.is_negative())
                            .then(|| value.scalar_token())
                            .flatten()
                            .as_ref()
                            .and_then(|t| match t.text() {
                                "true" => Some(true),
                                "false" => Some(false),
                                _ => None,
                            });
                        if let Some(flag) = parsed {
                            hyperlink = flag;
                        } else {
                            diagnostics.push(Diagnostic::invalid_field_argument(
                                &call_name,
                                "hyperlink",
                                "`true` or `false`",
                                value.origin(),
                            ));
                        }
                    }
                    _ => {
                        diagnostics.push(Diagnostic::unsupported_field_argument(
                            &call_name,
                            argument_name,
                            arg_span,
                        ));
                    }
                }
            } else {
                if name_seen {
                    diagnostics.push(Diagnostic::duplicate_field_argument(
                        &call_name,
                        "name",
                        argument_origin,
                    ));
                    continue;
                }
                name_seen = true;
                Self::lower_bookmark_ref_name(&call_name, value, &mut name, &mut diagnostics);
            }
        }
        if !name_seen {
            diagnostics.push(Diagnostic::missing_field_argument(
                &call_name, "name", origin,
            ));
        }
        if suppress_non_delimiters && mode == ReferenceMode::Text {
            diagnostics.push(Diagnostic::invalid_field_argument(
                &call_name,
                "suppress_non_delimiters",
                "`suppress_non_delimiters: true` requires `mode: .number`, `.number_no_context`, or `.number_full`",
                suppress_span,
            ));
        }
        let Some(name) = name else {
            return Err(diagnostics);
        };
        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }
        let kind = if reference_kind {
            InlineFieldKind::PageReference(name)
        } else {
            InlineFieldKind::Reference {
                target: name,
                mode,
                suppress_non_delimiters,
                hyperlink,
                cached_result: None,
            }
        };
        Ok(InlineFieldIntent::new(kind, origin))
    }

    fn lower_bookmark_ref_name(
        call_name: &str,
        value: syntax::Expression,
        name: &mut Option<BookmarkName>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let Some(token) = value.scalar_token().filter(|token| {
            !value.is_negative() && token.kind() == syntax::SyntaxKind::StringLiteral
        }) else {
            diagnostics.push(Diagnostic::invalid_field_argument(
                call_name,
                "name",
                "a non-empty string",
                value.origin(),
            ));
            return;
        };
        let name_origin = SourceSpan::from_range(token.text_range());
        match Self::decode_string_literal(token.text(), name_origin) {
            Ok((value, _)) if !value.is_empty() => {
                *name = Some(BookmarkName::new(value, name_origin));
            }
            Ok(_) => diagnostics.push(Diagnostic::invalid_field_argument(
                call_name,
                "name",
                "a non-empty string",
                value.origin(),
            )),
            Err(diagnostic) => diagnostics.push(diagnostic),
        }
    }

    fn lower_style_ref_field(
        call: &syntax::FieldCall,
        style_names: StyleNames<'_>,
        origin: SourceSpan,
    ) -> Result<InlineFieldIntent, Vec<Diagnostic>> {
        const CONSTRUCTOR: &str = "word.style_ref";
        let mut target = None;
        let mut style_seen = false;
        let mut include_number = false;
        let mut number_seen = false;
        let mut diagnostics = Vec::new();

        for argument in call.call_arguments() {
            let argument_origin = argument.origin();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed field argument has no value",
                    argument_origin,
                ));
                continue;
            };
            match argument.name() {
                None => {
                    if style_seen {
                        diagnostics.push(Diagnostic::duplicate_field_argument(
                            CONSTRUCTOR,
                            "style",
                            argument_origin,
                        ));
                        continue;
                    }
                    style_seen = true;
                    target = Self::lower_style_ref_target(value, style_names, &mut diagnostics);
                }
                Some(name_token) => {
                    let name = name_token.text();
                    let name_span = SourceSpan::from_range(name_token.text_range());
                    match name {
                        "style" => {
                            if style_seen {
                                diagnostics.push(Diagnostic::duplicate_field_argument(
                                    CONSTRUCTOR,
                                    "style",
                                    name_span,
                                ));
                                continue;
                            }
                            style_seen = true;
                            target =
                                Self::lower_style_ref_target(value, style_names, &mut diagnostics);
                        }
                        "number" => {
                            if number_seen {
                                diagnostics.push(Diagnostic::duplicate_field_argument(
                                    CONSTRUCTOR,
                                    "number",
                                    name_span,
                                ));
                                continue;
                            }
                            number_seen = true;
                            match Self::lower_field_boolean(CONSTRUCTOR, "number", value) {
                                Ok(flag) => include_number = flag,
                                Err(diagnostic) => diagnostics.push(diagnostic),
                            }
                        }
                        unsupported => {
                            diagnostics.push(Diagnostic::unsupported_field_argument(
                                CONSTRUCTOR,
                                unsupported,
                                name_span,
                            ));
                        }
                    }
                }
            }
        }

        if !style_seen {
            diagnostics.push(Diagnostic::missing_field_argument(
                CONSTRUCTOR,
                "style",
                origin,
            ));
        }
        let Some(target) = target else {
            return Err(diagnostics);
        };
        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }
        Ok(InlineFieldIntent::new(
            InlineFieldKind::StyleReference {
                target,
                include_number,
            },
            origin,
        ))
    }

    fn lower_style_ref_target(
        value: syntax::Expression,
        style_names: StyleNames<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<StyleRefTarget> {
        const EXPECTED: &str = "a paragraph style reference such as `word.styles.heading1`, `word.styles.normal`, or `styles.<body>`";
        let Some(reference) = Self::qualified_name(&value) else {
            diagnostics.push(Diagnostic::invalid_field_argument(
                "word.style_ref",
                "style",
                EXPECTED,
                value.origin(),
            ));
            return None;
        };
        if let Some(member) = reference.strip_prefix("word.styles.") {
            if member == "normal" {
                return Some(StyleRefTarget::Normal);
            }
            if let Some(level_text) = member.strip_prefix("heading")
                && level_text.len() == 1
                && (b'1'..=b'9').contains(&level_text.as_bytes()[0])
            {
                return Some(StyleRefTarget::Heading(level_text.as_bytes()[0] - b'0'));
            }
            diagnostics.push(Diagnostic::unknown_style(&reference, value.origin()));
            return None;
        }
        match style_names.resolve_paragraph_style(&reference, value.origin(), diagnostics) {
            Ok(Some(id)) => Some(StyleRefTarget::Custom(id)),
            Ok(None) => None,
            Err(()) => {
                diagnostics.push(Diagnostic::invalid_field_argument(
                    "word.style_ref",
                    "style",
                    EXPECTED,
                    value.origin(),
                ));
                None
            }
        }
    }

    pub(super) fn lower_break_block(
        break_block: syntax::BreakBlock,
    ) -> Result<(BlockBreakKind, SourceSpan), Vec<Diagnostic>> {
        let origin = break_block.origin();
        let Some(kind_token) = break_block.kind_token() else {
            return Err(vec![Diagnostic::internal_invariant(
                "parsed break block has no directive name",
                origin,
            )]);
        };
        let directive = kind_token.text();
        let kind = match directive {
            "page_break" => BlockBreakKind::Page,
            "column_break" => BlockBreakKind::Column,
            _ => {
                return Err(vec![Diagnostic::internal_invariant(
                    "parsed break block has unknown directive name",
                    origin,
                )]);
            }
        };
        let mut diagnostics = Vec::new();
        for argument in break_block.call_arguments() {
            let name = argument
                .name()
                .map_or_else(|| "<positional>".to_owned(), |t| t.text().to_owned());
            let span = argument.name().map_or_else(
                || argument.origin(),
                |t| SourceSpan::from_range(t.text_range()),
            );
            diagnostics.push(Diagnostic::unsupported_break_argument(
                directive, &name, span,
            ));
        }
        if diagnostics.is_empty() {
            Ok((kind, origin))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_inline_break(
        inline_break: syntax::InlineBreak,
    ) -> Result<(InlineBreakKind, SourceSpan), Vec<Diagnostic>> {
        let origin = inline_break.origin();
        let Some(kind_token) = inline_break.kind_token() else {
            return Err(vec![Diagnostic::internal_invariant(
                "parsed inline break has no directive name",
                origin,
            )]);
        };
        let directive = kind_token.text();
        let mut diagnostics = Vec::new();
        match directive {
            "page_break" | "column_break" => {
                for argument in inline_break.call_arguments() {
                    let name = argument
                        .name()
                        .map_or_else(|| "<positional>".to_owned(), |t| t.text().to_owned());
                    let span = argument.name().map_or_else(
                        || argument.origin(),
                        |t| SourceSpan::from_range(t.text_range()),
                    );
                    diagnostics.push(Diagnostic::unsupported_break_argument(
                        directive, &name, span,
                    ));
                }
                if diagnostics.is_empty() {
                    let kind = if directive == "page_break" {
                        InlineBreakKind::Page
                    } else {
                        InlineBreakKind::Column
                    };
                    Ok((kind, origin))
                } else {
                    Err(diagnostics)
                }
            }
            "br" => {
                let mut clear = None;
                let mut clear_seen = false;
                for argument in inline_break.call_arguments() {
                    let argument_origin = argument.origin();
                    let Some(name_token) = argument.name() else {
                        diagnostics.push(Diagnostic::unsupported_break_argument(
                            "br",
                            "<positional>",
                            argument_origin,
                        ));
                        continue;
                    };
                    let name = name_token.text();
                    let name_span = SourceSpan::from_range(name_token.text_range());
                    if name != "clear" {
                        diagnostics.push(Diagnostic::unsupported_break_argument(
                            "br", name, name_span,
                        ));
                        continue;
                    }
                    if clear_seen {
                        diagnostics.push(Diagnostic::duplicate_break_argument("clear", name_span));
                        continue;
                    }
                    clear_seen = true;
                    let Some(value) = argument.value() else {
                        diagnostics.push(Diagnostic::internal_invariant(
                            "parsed break argument has no value",
                            argument_origin,
                        ));
                        continue;
                    };
                    let parsed = value.dot_variant().and_then(|token| match token.text() {
                        "none" => Some(BreakClear::None),
                        "left" => Some(BreakClear::Left),
                        "right" => Some(BreakClear::Right),
                        "all" => Some(BreakClear::All),
                        _ => None,
                    });
                    if let Some(parsed) = parsed {
                        clear = Some(parsed);
                    } else {
                        diagnostics.push(Diagnostic::invalid_break_argument(
                            "clear",
                            "`.none`, `.left`, `.right`, or `.all`",
                            value.origin(),
                        ));
                    }
                }
                if diagnostics.is_empty() {
                    Ok((InlineBreakKind::Line { clear }, origin))
                } else {
                    Err(diagnostics)
                }
            }
            _ => Err(vec![Diagnostic::internal_invariant(
                "parsed inline break has unknown directive name",
                origin,
            )]),
        }
    }

    fn lower_inline_tab(inline_tab: syntax::InlineTab) -> Result<SourceSpan, Vec<Diagnostic>> {
        let origin = inline_tab.origin();
        let mut diagnostics = Vec::new();
        for argument in inline_tab.call_arguments() {
            let name = argument
                .name()
                .map_or_else(|| "<positional>".to_owned(), |t| t.text().to_owned());
            let span = argument.name().map_or_else(
                || argument.origin(),
                |t| SourceSpan::from_range(t.text_range()),
            );
            diagnostics.push(Diagnostic::unsupported_break_argument("tab", &name, span));
        }
        if diagnostics.is_empty() {
            Ok(origin)
        } else {
            Err(diagnostics)
        }
    }

    fn lower_inline_symbol(
        inline_symbol: syntax::InlineSymbol,
    ) -> Result<InlineSymbol, Vec<Diagnostic>> {
        const MAX_FONT_NAME_CHARACTERS: usize = 31;
        const FONT_EXPECTED: &str = "a non-empty font name string of at most 31 characters";
        const CHAR_EXPECTED: &str =
            "a 1 to 4 hex digit codepoint string between `0001` and `FFFF` (e.g. `\"F052\"`)";

        let origin = inline_symbol.origin();
        let mut font = None;
        let mut font_seen = false;
        let mut char_code = None;
        let mut char_seen = false;
        let mut diagnostics = Vec::new();

        for argument in inline_symbol.call_arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::unsupported_symbol_argument(
                    "<positional>",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let name_span = SourceSpan::from_range(name_token.text_range());
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed symbol argument has no value",
                    argument_origin,
                ));
                continue;
            };
            match name {
                "font" => {
                    if font_seen {
                        diagnostics.push(Diagnostic::duplicate_symbol_argument("font", name_span));
                        continue;
                    }
                    font_seen = true;
                    let Some(token) = value.scalar_token().filter(|token| {
                        !value.is_negative() && token.kind() == syntax::SyntaxKind::StringLiteral
                    }) else {
                        diagnostics.push(Diagnostic::invalid_symbol_argument(
                            "font",
                            FONT_EXPECTED,
                            value.origin(),
                        ));
                        continue;
                    };
                    let token_origin = SourceSpan::from_range(token.text_range());
                    match Self::decode_string_literal(token.text(), token_origin) {
                        Ok((decoded, provenance))
                            if !decoded.trim().is_empty()
                                && decoded.chars().count() <= MAX_FONT_NAME_CHARACTERS =>
                        {
                            font =
                                Some(TextFragment::from_source(decoded, provenance, token_origin));
                        }
                        Ok(_) => diagnostics.push(Diagnostic::invalid_symbol_argument(
                            "font",
                            FONT_EXPECTED,
                            value.origin(),
                        )),
                        Err(error) => diagnostics.push(error),
                    }
                }
                "char" => {
                    if char_seen {
                        diagnostics.push(Diagnostic::duplicate_symbol_argument("char", name_span));
                        continue;
                    }
                    char_seen = true;
                    let Some(token) = value.scalar_token().filter(|token| {
                        !value.is_negative() && token.kind() == syntax::SyntaxKind::StringLiteral
                    }) else {
                        diagnostics.push(Diagnostic::invalid_symbol_argument(
                            "char",
                            CHAR_EXPECTED,
                            value.origin(),
                        ));
                        continue;
                    };
                    let token_origin = SourceSpan::from_range(token.text_range());
                    match Self::decode_string_literal(token.text(), token_origin) {
                        Ok((decoded, _)) => {
                            let hex = decoded
                                .strip_prefix("0x")
                                .or_else(|| decoded.strip_prefix("0X"))
                                .or_else(|| decoded.strip_prefix("U+"))
                                .or_else(|| decoded.strip_prefix("u+"))
                                .unwrap_or(decoded.as_str());
                            let parsed = if (1..=4).contains(&hex.len())
                                && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
                            {
                                u16::from_str_radix(hex, 16).ok().filter(|code| *code != 0)
                            } else {
                                None
                            };
                            if let Some(code) = parsed {
                                char_code = Some(code);
                            } else {
                                diagnostics.push(Diagnostic::invalid_symbol_argument(
                                    "char",
                                    CHAR_EXPECTED,
                                    value.origin(),
                                ));
                            }
                        }
                        Err(error) => diagnostics.push(error),
                    }
                }
                _ => diagnostics.push(Diagnostic::unsupported_symbol_argument(name, name_span)),
            }
        }

        if !font_seen {
            diagnostics.push(Diagnostic::missing_symbol_argument("font", origin));
        }
        if !char_seen {
            diagnostics.push(Diagnostic::missing_symbol_argument("char", origin));
        }

        if diagnostics.is_empty()
            && let (Some(font), Some(char_code)) = (font, char_code)
        {
            Ok(InlineSymbol::new(font, char_code, origin))
        } else {
            Err(diagnostics)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_link(
        link: syntax::Link,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<Hyperlink, Vec<Diagnostic>> {
        let origin = link.origin();
        let mut url = None;
        let mut url_seen = false;
        let mut bookmark = None;
        let mut bookmark_seen = false;
        let mut tooltip = None;
        let mut tooltip_seen = false;
        let mut diagnostics = Vec::new();

        for argument in link.call_arguments() {
            let argument_origin = argument.origin();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed link argument has no value",
                    argument_origin,
                ));
                continue;
            };
            match argument.name() {
                None => {
                    if url_seen {
                        diagnostics
                            .push(Diagnostic::duplicate_link_argument("url", argument_origin));
                        continue;
                    }
                    url_seen = true;
                    url = Self::lower_link_url(value, &mut diagnostics);
                }
                Some(name_token) => {
                    let name = name_token.text();
                    let name_span = SourceSpan::from_range(name_token.text_range());
                    match name {
                        "url" => {
                            if url_seen {
                                diagnostics
                                    .push(Diagnostic::duplicate_link_argument("url", name_span));
                                continue;
                            }
                            url_seen = true;
                            url = Self::lower_link_url(value, &mut diagnostics);
                        }
                        "bookmark" => {
                            if bookmark_seen {
                                diagnostics.push(Diagnostic::duplicate_link_argument(
                                    "bookmark", name_span,
                                ));
                                continue;
                            }
                            bookmark_seen = true;
                            let Some(token) = value.scalar_token().filter(|token| {
                                !value.is_negative()
                                    && token.kind() == syntax::SyntaxKind::StringLiteral
                            }) else {
                                diagnostics.push(Diagnostic::invalid_link_argument(
                                    "bookmark",
                                    "a non-empty bookmark name string",
                                    value.origin(),
                                ));
                                continue;
                            };
                            let token_origin = SourceSpan::from_range(token.text_range());
                            match Self::decode_string_literal(token.text(), token_origin) {
                                Ok((text, _)) if !text.is_empty() => {
                                    bookmark = Some(BookmarkName::new(text, token_origin));
                                }
                                Ok(_) => diagnostics.push(Diagnostic::invalid_link_argument(
                                    "bookmark",
                                    "a non-empty bookmark name string",
                                    value.origin(),
                                )),
                                Err(error) => diagnostics.push(error),
                            }
                        }
                        "tooltip" => {
                            if tooltip_seen {
                                diagnostics.push(Diagnostic::duplicate_link_argument(
                                    "tooltip", name_span,
                                ));
                                continue;
                            }
                            tooltip_seen = true;
                            let Some(token) = value.scalar_token().filter(|token| {
                                !value.is_negative()
                                    && token.kind() == syntax::SyntaxKind::StringLiteral
                            }) else {
                                diagnostics.push(Diagnostic::invalid_link_argument(
                                    "tooltip",
                                    "a non-empty string",
                                    value.origin(),
                                ));
                                continue;
                            };
                            let token_origin = SourceSpan::from_range(token.text_range());
                            match Self::decode_string_literal(token.text(), token_origin) {
                                Ok((text, provenance)) if !text.is_empty() => {
                                    tooltip = Some(TextFragment::from_source(
                                        text,
                                        provenance,
                                        token_origin,
                                    ));
                                }
                                Ok(_) => diagnostics.push(Diagnostic::invalid_link_argument(
                                    "tooltip",
                                    "a non-empty string",
                                    value.origin(),
                                )),
                                Err(error) => diagnostics.push(error),
                            }
                        }
                        unsupported => {
                            diagnostics.push(Diagnostic::unsupported_link_argument(
                                unsupported,
                                name_span,
                            ));
                        }
                    }
                }
            }
        }

        if url_seen && bookmark_seen {
            diagnostics.push(Diagnostic::invalid_link_argument(
                "url",
                "specified without `bookmark` (choose either `url` or `bookmark`)",
                origin,
            ));
        } else if !url_seen && !bookmark_seen {
            diagnostics.push(Diagnostic::missing_link_argument(origin));
        }

        let content = match link.content() {
            Some(content) if content.items().next().is_some() => {
                let diagnostics_before = diagnostics.len();
                Self::validate_link_content(&content, &mut diagnostics);
                if diagnostics.len() == diagnostics_before {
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
                } else {
                    InlineSequence::new()
                }
            }
            _ => {
                diagnostics.push(Diagnostic::empty_link(origin));
                InlineSequence::new()
            }
        };

        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }
        let target = if let Some(url) = url {
            LinkTarget::Url(url)
        } else if let Some(bookmark) = bookmark {
            LinkTarget::Bookmark(bookmark)
        } else {
            return Err(vec![Diagnostic::missing_link_argument(origin)]);
        };
        Ok(Hyperlink::new(target, tooltip, content, origin))
    }

    fn lower_link_url(
        value: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextFragment> {
        const EXPECTED: &str =
            "a valid `http://`, `https://`, `mailto:`, or `tel:` URL without whitespace";
        let Some(token) = value.scalar_token().filter(|token| {
            !value.is_negative() && token.kind() == syntax::SyntaxKind::StringLiteral
        }) else {
            diagnostics.push(Diagnostic::invalid_link_argument(
                "url",
                EXPECTED,
                value.origin(),
            ));
            return None;
        };
        let token_origin = SourceSpan::from_range(token.text_range());
        let (decoded, provenance) = match Self::decode_string_literal(token.text(), token_origin) {
            Ok(decoded) => decoded,
            Err(error) => {
                diagnostics.push(error);
                return None;
            }
        };
        if !Self::is_supported_link_url(&decoded) {
            diagnostics.push(Diagnostic::invalid_link_argument(
                "url",
                EXPECTED,
                value.origin(),
            ));
            return None;
        }
        Some(TextFragment::from_source(decoded, provenance, token_origin))
    }

    fn is_supported_link_url(url: &str) -> bool {
        if url.is_empty() || url.bytes().any(|byte| byte <= 0x20 || byte == 0x7F) {
            return false;
        }
        let Some((scheme, rest)) = url.split_once(':') else {
            return false;
        };
        if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
            let Some(after_slashes) = rest.strip_prefix("//") else {
                return false;
            };
            let host = after_slashes
                .split(['/', '?', '#'])
                .next()
                .unwrap_or_default();
            !host.is_empty()
        } else if scheme.eq_ignore_ascii_case("mailto") || scheme.eq_ignore_ascii_case("tel") {
            !rest.is_empty()
        } else {
            false
        }
    }

    fn validate_link_content(content: &syntax::InlineSequence, diagnostics: &mut Vec<Diagnostic>) {
        for inline in content.items() {
            match inline {
                syntax::Inline::Link(nested) => {
                    diagnostics.push(Diagnostic::nested_link(nested.origin()));
                }
                syntax::Inline::Strong(span)
                | syntax::Inline::Emphasis(span)
                | syntax::Inline::Underline(span)
                | syntax::Inline::Superscript(span)
                | syntax::Inline::Subscript(span)
                | syntax::Inline::Strikethrough(span) => {
                    if let Some(inner) = span.content() {
                        Self::validate_link_content(&inner, diagnostics);
                    }
                }
                syntax::Inline::Span(span) => {
                    if let Some(inner) = span.content() {
                        Self::validate_link_content(&inner, diagnostics);
                    }
                }
                syntax::Inline::Bookmark(bookmark) => {
                    if let Some(inner) = bookmark.content() {
                        Self::validate_link_content(&inner, diagnostics);
                    }
                }
                syntax::Inline::Comment(comment) => {
                    if let Some(inner) = comment.content() {
                        Self::validate_link_content(&inner, diagnostics);
                    }
                }
                syntax::Inline::Revision(revision) => {
                    if let Some(inner) = revision.content() {
                        Self::validate_link_content(&inner, diagnostics);
                    }
                }
                syntax::Inline::ContentControl(control) => {
                    if let Some(inner) = control.content() {
                        Self::validate_link_content(&inner, diagnostics);
                    }
                }
                syntax::Inline::Text(_)
                | syntax::Inline::Value(_)
                | syntax::Inline::Field(_)
                | syntax::Inline::Note(_)
                | syntax::Inline::Break(_)
                | syntax::Inline::Tab(_)
                | syntax::Inline::Symbol(_)
                | syntax::Inline::Image(_)
                | syntax::Inline::Math(_) => {}
                syntax::Inline::Cite(cite) => {
                    diagnostics.push(Diagnostic::nested_link(cite.origin()));
                }
            }
        }
    }
}
