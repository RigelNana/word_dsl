use crate::source::{DocumentSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan, TextProvenance};
use crate::syntax;
#[cfg(test)]
mod tests;

pub(crate) struct Document {
    section: Section,
    origin: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

impl Document {
    pub(crate) fn into_parts(self) -> (Section, SourceSpan, DocumentSyntaxOrigin) {
        (self.section, self.origin, self.syntax)
    }
}

pub(crate) struct Section {
    blocks: Vec<Block>,
    origin: SourceSpan,
}

impl Section {
    pub(crate) fn into_parts(self) -> (Vec<Block>, SourceSpan) {
        (self.blocks, self.origin)
    }
}

pub(crate) enum Block {
    Paragraph(Paragraph),
}

pub(crate) struct Paragraph {
    text: String,
    origin: SourceSpan,
    text_provenance: TextProvenance,
    syntax: ParagraphSyntaxOrigin,
}

impl Paragraph {
    pub(crate) fn into_parts(self) -> (String, SourceSpan, TextProvenance, ParagraphSyntaxOrigin) {
        (self.text, self.origin, self.text_provenance, self.syntax)
    }
}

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
        Document {
            section: Section { blocks, origin },
            origin,
            syntax,
        }
    }

    fn lower_explicit_paragraph(paragraph: syntax::Paragraph) -> Paragraph {
        let mut text_provenance = TextProvenance::new();
        let text = if let Some(token) = paragraph.text_token() {
            let text = token.text().to_owned();
            text_provenance.push(0, text.len(), SourceSpan::from_range(token.text_range()));
            text
        } else {
            String::new()
        };
        Paragraph {
            text,
            origin: paragraph.origin(),
            text_provenance,
            syntax: ParagraphSyntaxOrigin::Explicit,
        }
    }

    fn lower_prose_paragraph(paragraph: syntax::ProseParagraph) -> Paragraph {
        let mut text = String::new();
        let mut text_provenance = TextProvenance::new();
        let mut line_count = 0_u32;
        let mut escaped_line_count = 0_u32;

        for line in paragraph.lines() {
            if line_count > 0 {
                text.push(' ');
            }
            if line.is_escaped() {
                escaped_line_count += 1;
            }
            if let Some(token) = line.text_token() {
                let output_start = text.len();
                text.push_str(token.text());
                text_provenance.push(
                    output_start,
                    token.text().len(),
                    SourceSpan::from_range(token.text_range()),
                );
            }
            line_count += 1;
        }

        Paragraph {
            text,
            origin: paragraph.origin(),
            text_provenance,
            syntax: ParagraphSyntaxOrigin::Prose {
                line_count,
                escaped_line_count,
            },
        }
    }
}
