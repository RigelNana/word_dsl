use crate::source::{DocumentSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan, TextProvenance};
use crate::syntax;

use super::{Block, Document, Inline, InlineSequence, Paragraph, Section, TextFragment};

pub(crate) struct SurfaceDesugar {
    document: syntax::Document,
}

impl SurfaceDesugar {
    pub(crate) const fn new(document: syntax::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Document {
        let syntax = if self.document.is_explicit() {
            DocumentSyntaxOrigin::Explicit
        } else {
            DocumentSyntaxOrigin::Implicit
        };
        let origin = self.document.origin();
        let blocks = self
            .document
            .blocks()
            .map(|block| match block {
                syntax::Block::Paragraph(paragraph) => {
                    Block::Paragraph(Self::lower_explicit_paragraph(paragraph))
                }
                syntax::Block::Prose(paragraph) => {
                    Block::Paragraph(Self::lower_prose_paragraph(paragraph))
                }
            })
            .collect();
        Document::new(Section::new(blocks, origin), origin, syntax)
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
