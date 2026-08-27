use super::*;

impl SurfaceDesugar {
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
                None,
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
                            style_names,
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
                syntax::Inline::Field(field) => match Self::lower_inline_field(field) {
                    Ok(field) => content.push(Inline::Field(field)),
                    Err(field_diagnostics) => diagnostics.extend(field_diagnostics),
                },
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
                        Ok((style, span_content, span_origin)) => content.push(Inline::Span {
                            style,
                            content: span_content,
                            origin: span_origin,
                        }),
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
    ) -> Result<(CharacterStyleId, InlineSequence, SourceSpan), Vec<Diagnostic>> {
        let mut diagnostics = Vec::new();
        let origin = span.origin();
        let mut style = None;
        let mut style_seen = false;
        for argument in span.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed span argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed span argument has no value",
                    argument_origin,
                ));
                continue;
            };
            match name {
                "style" => {
                    if style_seen {
                        diagnostics
                            .push(Diagnostic::duplicate_span_argument(name, argument_origin));
                    } else {
                        style_seen = true;
                        style =
                            Self::lower_span_style_reference(value, style_names, &mut diagnostics);
                    }
                }
                unsupported => diagnostics.push(Diagnostic::unsupported_span_argument(
                    unsupported,
                    argument_origin,
                )),
            }
        }
        if !style_seen {
            diagnostics.push(Diagnostic::missing_span_style_argument(origin));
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
            Ok((style.expect("validated span has a style"), content, origin))
        } else {
            Err(diagnostics)
        }
    }
    fn lower_span_style_reference(
        value: syntax::Expression,
        style_names: StyleNames<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<CharacterStyleId> {
        let Some(reference) = Self::qualified_name(&value) else {
            diagnostics.push(Diagnostic::invalid_span_argument(
                "style",
                "a typed character style reference such as `styles.code`",
                value.origin(),
            ));
            return None;
        };
        let Some(style_name) = reference.strip_prefix("styles.") else {
            diagnostics.push(Diagnostic::invalid_span_argument(
                "style",
                "a typed character style reference such as `styles.code`",
                value.origin(),
            ));
            return None;
        };
        if let Some(id) = style_names.characters.get(style_name) {
            Some(*id)
        } else if style_names.paragraphs.contains_key(style_name) {
            diagnostics.push(Diagnostic::wrong_style_kind(
                style_name,
                "paragraph",
                "character",
                value.origin(),
            ));
            None
        } else {
            diagnostics.push(Diagnostic::unknown_character_style(
                style_name,
                value.origin(),
            ));
            None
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
        let mut kind = None;
        let mut author = None;
        let mut date = None;
        let mut kind_seen = false;
        let mut author_seen = false;
        let mut date_seen = false;
        let mut diagnostics = Vec::new();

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
                "kind" => &mut kind_seen,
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
            if name == "kind" {
                kind = match value.scalar_token().filter(|token| {
                    !value.is_negative() && token.kind() == syntax::SyntaxKind::Identifier
                }) {
                    Some(token) if token.text() == "insert" => Some(RevisionKind::Insert),
                    Some(token) if token.text() == "delete" => Some(RevisionKind::Delete),
                    _ => {
                        diagnostics.push(Diagnostic::invalid_revision_argument(
                            name,
                            "`insert` or `delete`",
                            value.origin(),
                        ));
                        None
                    }
                };
                continue;
            }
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

        if !kind_seen {
            diagnostics.push(Diagnostic::missing_revision_argument("kind", origin));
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
                syntax::Inline::Text(_) | syntax::Inline::Value(_) => {}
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
        for argument in bookmark.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed bookmark argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let argument_name = name_token.text();
            if argument_name != "name" {
                diagnostics.push(Diagnostic::unsupported_bookmark_argument(
                    argument_name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
                continue;
            }
            if name_seen {
                diagnostics.push(Diagnostic::duplicate_bookmark_argument(
                    argument_name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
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
                    argument_name,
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
                    argument_name,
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
        let blocks = Self::lower_blocks(
            comment.blocks(),
            style_names,
            content_controls,
            InlineCatalogs::new(notes, bookmarks, comments, revisions),
            ContentStory::CommentBody,
            &mut diagnostics,
        );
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

        let mut kind = None;
        let mut kind_seen = false;
        let mut diagnostics = Vec::new();
        for argument in note.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed note argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            if name != "kind" {
                diagnostics.push(Diagnostic::unsupported_note_argument(
                    name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
                continue;
            }
            if kind_seen {
                diagnostics.push(Diagnostic::duplicate_note_argument(
                    name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
                continue;
            }
            kind_seen = true;
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed note argument has no value",
                    argument_origin,
                ));
                continue;
            };
            kind = value
                .scalar_token()
                .filter(|token| token.kind() == syntax::SyntaxKind::Identifier)
                .and_then(|token| match token.text() {
                    "footnote" => Some(NoteKind::Footnote),
                    "endnote" => Some(NoteKind::Endnote),
                    _ => None,
                });
            if kind.is_none() {
                diagnostics.push(Diagnostic::invalid_note_argument(
                    name,
                    "`footnote` or `endnote`",
                    value.origin(),
                ));
            }
        }
        if !kind_seen {
            diagnostics.push(Diagnostic::missing_note_argument(origin));
        }

        let blocks = Self::lower_blocks(
            note.blocks(),
            style_names,
            content_controls,
            InlineCatalogs::new(notes, bookmarks, comments, revisions),
            ContentStory::Note,
            &mut diagnostics,
        );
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
            "word.page_number" => {
                if let Some(argument) = call.arguments().next() {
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
            "word.page_count" => {
                if let Some(argument) = call.arguments().next() {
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
            "word.ref" => false,
            "word.page_ref" => true,
            _ => {
                return Err(vec![Diagnostic::unsupported_field_call(&call_name, origin)]);
            }
        };

        let mut name = None;
        let mut name_seen = false;
        let mut diagnostics = Vec::new();
        for argument in call.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed field argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let argument_name = name_token.text();
            if argument_name != "name" {
                diagnostics.push(Diagnostic::unsupported_field_argument(
                    &call_name,
                    argument_name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
                continue;
            }
            if name_seen {
                diagnostics.push(Diagnostic::duplicate_field_argument(
                    &call_name,
                    argument_name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
                continue;
            }
            name_seen = true;
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed field argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let Some(token) = value.scalar_token().filter(|token| {
                !value.is_negative() && token.kind() == syntax::SyntaxKind::StringLiteral
            }) else {
                diagnostics.push(Diagnostic::invalid_field_argument(
                    &call_name,
                    argument_name,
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
                Ok(_) => diagnostics.push(Diagnostic::invalid_field_argument(
                    &call_name,
                    argument_name,
                    "a non-empty string",
                    value.origin(),
                )),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if !name_seen {
            diagnostics.push(Diagnostic::missing_field_argument(
                &call_name, "name", origin,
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
            InlineFieldKind::Reference(name)
        };
        Ok(InlineFieldIntent::new(kind, origin))
    }
}
