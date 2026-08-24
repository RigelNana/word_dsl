use crate::hir;
use crate::source::{DocumentSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan, TextProvenance};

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
    body: Story,
    origin: SourceSpan,
}

impl Section {
    pub(crate) fn into_parts(self) -> (Story, SourceSpan) {
        (self.body, self.origin)
    }
}

pub(crate) struct Story {
    paragraphs: Vec<Paragraph>,
}

impl Story {
    pub(crate) fn into_paragraphs(self) -> Vec<Paragraph> {
        self.paragraphs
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

pub(crate) struct HirLower {
    document: hir::Document,
}

impl HirLower {
    pub(crate) const fn new(document: hir::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Document {
        let (paragraphs, origin, section_origin, syntax) = self.document.into_parts();
        let paragraphs = paragraphs
            .into_iter()
            .map(|paragraph| {
                let (text, origin, text_provenance, syntax) = paragraph.into_parts();
                Paragraph {
                    text,
                    origin,
                    text_provenance,
                    syntax,
                }
            })
            .collect();
        Document {
            section: Section {
                body: Story { paragraphs },
                origin: section_origin,
            },
            origin,
            syntax,
        }
    }
}
