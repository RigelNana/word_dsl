use crate::diagnostic::Diagnostic;
use crate::source::{
    DocumentSyntaxOrigin, HeadingSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan,
    TextProvenance,
};
use crate::syntax;

use super::{
    Block, Document, Heading, Inline, InlineSequence, ListBlock, ListItem, ListKind, ListStart,
    OutlineLevel, Paragraph, Section, TextFragment,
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
