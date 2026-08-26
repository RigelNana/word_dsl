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
    pub(super) fn lower_prose_paragraph(
        paragraph: syntax::ProseParagraph,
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
                match Self::lower_inline_sequence(line_content) {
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
    pub(super) fn lower_inline_sequence(
        sequence: syntax::InlineSequence,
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
                syntax::Inline::Strong(span) => match span.content() {
                    Some(span_content) => match Self::lower_inline_sequence(span_content) {
                        Ok(span_content) => content.push(Inline::Strong {
                            content: span_content,
                            origin: span.origin(),
                        }),
                        Err(mut inline_diagnostics) => {
                            diagnostics.append(&mut inline_diagnostics);
                        }
                    },
                    None => content.push(Inline::Strong {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Emphasis(span) => match span.content() {
                    Some(span_content) => match Self::lower_inline_sequence(span_content) {
                        Ok(span_content) => content.push(Inline::Emphasis {
                            content: span_content,
                            origin: span.origin(),
                        }),
                        Err(mut inline_diagnostics) => {
                            diagnostics.append(&mut inline_diagnostics);
                        }
                    },
                    None => content.push(Inline::Emphasis {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Underline(span) => match span.content() {
                    Some(span_content) => match Self::lower_inline_sequence(span_content) {
                        Ok(span_content) => content.push(Inline::Underline {
                            content: span_content,
                            origin: span.origin(),
                        }),
                        Err(mut inline_diagnostics) => {
                            diagnostics.append(&mut inline_diagnostics);
                        }
                    },
                    None => content.push(Inline::Underline {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Superscript(span) => match span.content() {
                    Some(span_content) => match Self::lower_inline_sequence(span_content) {
                        Ok(span_content) => content.push(Inline::Superscript {
                            content: span_content,
                            origin: span.origin(),
                        }),
                        Err(mut inline_diagnostics) => {
                            diagnostics.append(&mut inline_diagnostics);
                        }
                    },
                    None => content.push(Inline::Superscript {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Subscript(span) => match span.content() {
                    Some(span_content) => match Self::lower_inline_sequence(span_content) {
                        Ok(span_content) => content.push(Inline::Subscript {
                            content: span_content,
                            origin: span.origin(),
                        }),
                        Err(mut inline_diagnostics) => {
                            diagnostics.append(&mut inline_diagnostics);
                        }
                    },
                    None => content.push(Inline::Subscript {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Strikethrough(span) => match span.content() {
                    Some(span_content) => match Self::lower_inline_sequence(span_content) {
                        Ok(span_content) => content.push(Inline::Strikethrough {
                            content: span_content,
                            origin: span.origin(),
                        }),
                        Err(mut inline_diagnostics) => {
                            diagnostics.append(&mut inline_diagnostics);
                        }
                    },
                    None => content.push(Inline::Strikethrough {
                        content: InlineSequence::new(),
                        origin: span.origin(),
                    }),
                },
                syntax::Inline::Field(field) => match Self::lower_inline_field(field) {
                    Ok(field) => content.push(Inline::Field(field)),
                    Err(diagnostic) => diagnostics.push(diagnostic),
                },
            }
        }
        if diagnostics.is_empty() {
            Ok(content)
        } else {
            Err(diagnostics)
        }
    }
    pub(super) fn lower_inline_field(
        field: syntax::FieldInterpolation,
    ) -> Result<InlineFieldIntent, Diagnostic> {
        let origin = field.origin();
        let Some(call) = field.call() else {
            return Err(Diagnostic::internal_invariant(
                "parsed field interpolation has no call",
                origin,
            ));
        };
        let mut identifiers = call.identifiers();
        let Some(namespace) = identifiers.next() else {
            return Err(Diagnostic::internal_invariant(
                "parsed field call has no namespace",
                origin,
            ));
        };
        let Some(method) = identifiers.next() else {
            return Err(Diagnostic::internal_invariant(
                "parsed field call has no method",
                origin,
            ));
        };
        let call_name = format!("{}.{}", namespace.text(), method.text());
        let kind = match call_name.as_str() {
            "word.page_number" => InlineFieldKind::PageNumber,
            "word.page_count" => InlineFieldKind::PageCount,
            _ => return Err(Diagnostic::unsupported_field_call(&call_name, origin)),
        };
        if let Some(argument) = call.arguments().next() {
            let name = argument
                .name()
                .map_or_else(|| "<unnamed>".to_owned(), |token| token.text().to_owned());
            return Err(Diagnostic::unsupported_field_argument(
                &call_name,
                &name,
                argument.origin(),
            ));
        }
        Ok(InlineFieldIntent::new(kind, origin))
    }
}
