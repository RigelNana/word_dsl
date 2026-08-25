use crate::diagnostic::Diagnostic;
use crate::source::{
    DocumentSyntaxOrigin, HeadingSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan,
    TextProvenance,
};
use crate::syntax;

use super::{
    Block, Document, Heading, Inline, InlineSequence, Length, LengthUnit, ListBlock, ListItem,
    ListKind, ListStart, OutlineLevel, Paragraph, Section, Table, TableCell, TableRow,
    TextFragment,
};

pub(crate) struct SurfaceDesugar {
    document: syntax::Document,
}

impl SurfaceDesugar {
    pub(crate) const fn new(document: syntax::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Result<Document, Vec<Diagnostic>> {
        let syntax = if self.document.is_explicit() {
            DocumentSyntaxOrigin::Explicit
        } else {
            DocumentSyntaxOrigin::Implicit
        };
        let origin = self.document.origin();
        let mut blocks = Vec::new();
        let mut diagnostics = Vec::new();
        for block in self.document.blocks() {
            match block {
                syntax::Block::Paragraph(paragraph) => {
                    blocks.push(Block::Paragraph(Self::lower_explicit_paragraph(paragraph)));
                }
                syntax::Block::Heading(heading) => match Self::lower_heading(heading) {
                    Ok(heading) => blocks.push(Block::Heading(heading)),
                    Err(diagnostic) => diagnostics.push(diagnostic),
                },
                syntax::Block::List(list) => match Self::lower_list(list) {
                    Ok(list) => blocks.push(Block::List(list)),
                    Err(diagnostic) => diagnostics.push(diagnostic),
                },
                syntax::Block::Table(table) => match Self::lower_table(table) {
                    Ok(table) => blocks.push(Block::Table(table)),
                    Err(mut table_diagnostics) => diagnostics.append(&mut table_diagnostics),
                },
                syntax::Block::Prose(paragraph) => {
                    blocks.push(Block::Paragraph(Self::lower_prose_paragraph(paragraph)));
                }
            }
        }
        if diagnostics.is_empty() {
            Ok(Document::new(Section::new(blocks, origin), origin, syntax))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_heading(heading: syntax::Heading) -> Result<Heading, Diagnostic> {
        let origin = heading.origin();
        let syntax = if heading.is_markdown() {
            HeadingSyntaxOrigin::Markdown
        } else {
            HeadingSyntaxOrigin::Explicit
        };
        let Some(level_token) = heading.level_token() else {
            return Err(Diagnostic::internal_invariant(
                "parsed heading has no level token",
                origin,
            ));
        };
        let raw_level = level_token.text();
        let level_value = match syntax {
            HeadingSyntaxOrigin::Markdown => u8::try_from(raw_level.len()).ok(),
            HeadingSyntaxOrigin::Explicit => raw_level.parse::<u8>().ok(),
        };
        let Some(level) = level_value.and_then(OutlineLevel::new) else {
            return Err(Diagnostic::invalid_heading_level(
                raw_level,
                SourceSpan::from_range(level_token.text_range()),
            ));
        };
        let content = heading
            .content()
            .map_or_else(InlineSequence::new, Self::lower_inline_sequence);
        Ok(Heading::new(level, content, origin, syntax))
    }

    fn lower_list(list: syntax::ListBlock) -> Result<ListBlock, Diagnostic> {
        let origin = list.origin();
        let syntax = if list.is_markdown() {
            ListSyntaxOrigin::Markdown
        } else {
            ListSyntaxOrigin::Explicit
        };
        let Some(kind_token) = list.kind_token() else {
            return Err(Diagnostic::internal_invariant(
                "parsed list has no kind token",
                origin,
            ));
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
            raw => return Err(Diagnostic::invalid_list_kind(raw, kind_span)),
        };

        let start_token = list.start_token();
        let start = match (kind, start_token) {
            (ListKind::Unordered, Some(token)) => {
                return Err(Diagnostic::invalid_unordered_list_start(
                    token.text(),
                    SourceSpan::from_range(token.text_range()),
                ));
            }
            (ListKind::Unordered, None) | (ListKind::Ordered, None) => ListStart::ONE,
            (ListKind::Ordered, Some(token)) => {
                let raw = token.text();
                let value = raw.parse::<u32>().ok().and_then(ListStart::new);
                let Some(value) = value else {
                    return Err(Diagnostic::invalid_list_start(
                        raw,
                        SourceSpan::from_range(token.text_range()),
                    ));
                };
                value
            }
        };
        let items = list
            .items()
            .map(|item| {
                let content = item
                    .content()
                    .map_or_else(InlineSequence::new, Self::lower_inline_sequence);
                ListItem::new(content, item.origin())
            })
            .collect();
        Ok(ListBlock::new(kind, start, items, origin, syntax))
    }

    fn lower_explicit_paragraph(paragraph: syntax::Paragraph) -> Paragraph {
        let content = paragraph
            .content()
            .map_or_else(InlineSequence::new, Self::lower_inline_sequence);
        Paragraph::new(content, paragraph.origin(), ParagraphSyntaxOrigin::Explicit)
    }
    fn lower_table(table: syntax::Table) -> Result<Table, Vec<Diagnostic>> {
        let origin = table.origin();
        let mut columns = None;
        let mut header = None;
        let mut rows = None;
        let mut diagnostics = Vec::new();

        for argument in table.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let slot = match name {
                "columns" => &mut columns,
                "header" => &mut header,
                "rows" => &mut rows,
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_table_argument(
                        unsupported,
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
            };
            if slot.is_some() {
                diagnostics.push(Diagnostic::duplicate_table_argument(
                    name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
            } else {
                *slot = Some(value);
            }
        }

        let parsed_columns = match columns {
            Some(value) => match Self::lower_table_columns(value) {
                Ok(columns) => Some(columns),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_table_argument("columns", origin));
                None
            }
        };
        let column_count = parsed_columns.as_ref().map(Vec::len);

        let parsed_header = match header {
            Some(value) => match Self::lower_table_row(value, "header", column_count) {
                Ok(row) => Some(row),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => None,
        };

        let parsed_rows = match rows {
            Some(value) => match Self::lower_table_rows(value, column_count) {
                Ok(rows) => Some(rows),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_table_argument("rows", origin));
                None
            }
        };

        match (parsed_columns, parsed_rows, diagnostics.is_empty()) {
            (Some(columns), Some(rows), true) => {
                Ok(Table::new(columns, parsed_header, rows, origin))
            }
            _ => Err(diagnostics),
        }
    }

    fn lower_table_columns(expression: syntax::Expression) -> Result<Vec<Length>, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                "columns",
                "a list of absolute lengths",
                origin,
            )]);
        };
        let list_origin = list.origin();
        let mut columns = Vec::new();
        let mut diagnostics = Vec::new();
        for item in list.items() {
            match Self::lower_length(item) {
                Ok(length) => columns.push(length),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if columns.is_empty() && diagnostics.is_empty() {
            diagnostics.push(Diagnostic::empty_table_columns(list_origin));
        }
        if diagnostics.is_empty() {
            let total = columns.iter().try_fold(0_u32, |total, length| {
                let (numerator, denominator, unit) = (*length).into_parts();
                let width = Self::length_to_twips(numerator, denominator, unit)?;
                total.checked_add(width)
            });
            if total.is_none() {
                diagnostics.push(Diagnostic::invalid_table_width(
                    "combined column widths overflow the Word table width",
                    list_origin,
                ));
            }
        }
        if diagnostics.is_empty() {
            Ok(columns)
        } else {
            Err(diagnostics)
        }
    }

    fn lower_length(expression: syntax::Expression) -> Result<Length, Diagnostic> {
        let origin = expression.origin();
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_table_width("<non-scalar>", origin));
        };
        let raw = token.text();
        if expression.is_negative() || token.kind() != syntax::SyntaxKind::LengthLiteral {
            let found = if expression.is_negative() {
                format!("-{raw}")
            } else {
                raw.to_owned()
            };
            return Err(Diagnostic::invalid_table_width(&found, origin));
        }
        let (number, unit) = if let Some(number) = raw.strip_suffix("pt") {
            (number, LengthUnit::Points)
        } else if let Some(number) = raw.strip_suffix("mm") {
            (number, LengthUnit::Millimeters)
        } else if let Some(number) = raw.strip_suffix("cm") {
            (number, LengthUnit::Centimeters)
        } else if let Some(number) = raw.strip_suffix("in") {
            (number, LengthUnit::Inches)
        } else {
            return Err(Diagnostic::invalid_table_width(raw, origin));
        };
        let Some((numerator, denominator)) = Self::parse_positive_decimal(number) else {
            return Err(Diagnostic::invalid_table_width(raw, origin));
        };
        if Self::length_to_twips(numerator, denominator, unit).is_none() {
            return Err(Diagnostic::invalid_table_width(raw, origin));
        }
        Ok(Length::new(numerator, denominator, unit))
    }

    fn parse_positive_decimal(raw: &str) -> Option<(u128, u128)> {
        let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
        let denominator = 10_u128.checked_pow(u32::try_from(fraction.len()).ok()?)?;
        let whole = whole.parse::<u128>().ok()?;
        let fraction = if fraction.is_empty() {
            0
        } else {
            fraction.parse::<u128>().ok()?
        };
        let numerator = whole.checked_mul(denominator)?.checked_add(fraction)?;
        (numerator > 0).then_some((numerator, denominator))
    }

    fn length_to_twips(numerator: u128, denominator: u128, unit: LengthUnit) -> Option<u32> {
        let (factor_numerator, factor_denominator) = match unit {
            LengthUnit::Points => (20_u128, 1_u128),
            LengthUnit::Millimeters => (7_200, 127),
            LengthUnit::Centimeters => (72_000, 127),
            LengthUnit::Inches => (1_440, 1),
        };
        let scaled_numerator = numerator.checked_mul(factor_numerator)?;
        let scaled_denominator = denominator.checked_mul(factor_denominator)?;
        let whole = scaled_numerator / scaled_denominator;
        let remainder = scaled_numerator % scaled_denominator;
        let rounded = whole
            .checked_add((remainder >= scaled_denominator / 2 + scaled_denominator % 2) as u128)?;
        let rounded = u32::try_from(rounded).ok()?;
        (rounded > 0).then_some(rounded)
    }

    fn lower_table_rows(
        expression: syntax::Expression,
        column_count: Option<usize>,
    ) -> Result<Vec<TableRow>, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                "rows",
                "a list of string lists",
                origin,
            )]);
        };
        let mut rows = Vec::new();
        let mut diagnostics = Vec::new();
        for row in list.items() {
            match Self::lower_table_row(row, "row", column_count) {
                Ok(row) => rows.push(row),
                Err(mut errors) => diagnostics.append(&mut errors),
            }
        }
        if diagnostics.is_empty() {
            Ok(rows)
        } else {
            Err(diagnostics)
        }
    }

    fn lower_table_row(
        expression: syntax::Expression,
        row_kind: &str,
        column_count: Option<usize>,
    ) -> Result<TableRow, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                row_kind,
                "a list of strings",
                origin,
            )]);
        };
        let mut cells = Vec::new();
        let mut diagnostics = Vec::new();
        for cell in list.items() {
            match Self::lower_table_cell(cell, row_kind) {
                Ok(cell) => cells.push(cell),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if let Some(expected) = column_count
            && cells.len() != expected
        {
            diagnostics.push(Diagnostic::table_column_mismatch(
                row_kind,
                expected,
                cells.len(),
                list.origin(),
            ));
        }
        if diagnostics.is_empty() {
            Ok(TableRow::new(cells, origin))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_table_cell(
        expression: syntax::Expression,
        row_kind: &str,
    ) -> Result<TableCell, Diagnostic> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() {
            return Err(Diagnostic::invalid_table_argument(
                row_kind,
                "a list containing only strings",
                origin,
            ));
        }
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_table_argument(
                row_kind,
                "a list containing only strings",
                origin,
            ));
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral {
            return Err(Diagnostic::invalid_table_argument(
                row_kind,
                "a list containing only strings",
                origin,
            ));
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, provenance) = Self::decode_string_literal(token.text(), token_origin)?;
        let mut content = InlineSequence::new();
        content.push(Inline::Text(TextFragment::from_source(
            text,
            provenance,
            token_origin,
        )));
        Ok(TableCell::new(content, origin))
    }

    fn decode_string_literal(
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

    fn lower_prose_paragraph(paragraph: syntax::ProseParagraph) -> Paragraph {
        let mut content = InlineSequence::new();
        let mut line_count = 0_u32;
        let mut escaped_line_count = 0_u32;

        for line in paragraph.lines() {
            if line_count > 0 {
                content.push_generated_text(" ");
            }
            if line.is_escaped() {
                escaped_line_count += 1;
            }
            if let Some(line_content) = line.content() {
                for inline in Self::lower_inline_sequence(line_content).into_items() {
                    content.push(inline);
                }
            }
            line_count += 1;
        }

        Paragraph::new(
            content,
            paragraph.origin(),
            ParagraphSyntaxOrigin::Prose {
                line_count,
                escaped_line_count,
            },
        )
    }

    fn lower_inline_sequence(sequence: syntax::InlineSequence) -> InlineSequence {
        let mut content = InlineSequence::new();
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
                syntax::Inline::Strong(span) => content.push(Inline::Strong {
                    content: span
                        .content()
                        .map_or_else(InlineSequence::new, Self::lower_inline_sequence),
                    origin: span.origin(),
                }),
                syntax::Inline::Emphasis(span) => content.push(Inline::Emphasis {
                    content: span
                        .content()
                        .map_or_else(InlineSequence::new, Self::lower_inline_sequence),
                    origin: span.origin(),
                }),
            }
        }
        content
    }
}
