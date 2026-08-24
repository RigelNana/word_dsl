use crate::core;
use crate::source::{DocumentSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan, TextProvenance};

pub(crate) struct Document {
    paragraphs: Vec<Paragraph>,
    origin: SourceSpan,
    section_origin: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

impl Document {
    pub(crate) fn into_parts(
        self,
    ) -> (Vec<Paragraph>, SourceSpan, SourceSpan, DocumentSyntaxOrigin) {
        (
            self.paragraphs,
            self.origin,
            self.section_origin,
            self.syntax,
        )
    }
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

pub(crate) struct CoreLower {
    document: core::Document,
}

impl CoreLower {
    pub(crate) const fn new(document: core::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Document {
        let (section, origin, syntax) = self.document.into_parts();
        let (blocks, section_origin) = section.into_parts();
        let paragraphs = blocks
            .into_iter()
            .map(|block| match block {
                core::Block::Paragraph(paragraph) => {
                    let (text, origin, text_provenance, syntax) = paragraph.into_parts();
                    Paragraph {
                        text,
                        origin,
                        text_provenance,
                        syntax,
                    }
                }
            })
            .collect();
        Document {
            paragraphs,
            origin,
            section_origin,
            syntax,
        }
    }
}
