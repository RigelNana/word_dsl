use crate::source::{DocumentSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan};

use super::InlineSequence;

pub(crate) struct Document {
    paragraphs: Vec<Paragraph>,
    origin: SourceSpan,
    section_origin: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

impl Document {
    pub(crate) const fn new(
        paragraphs: Vec<Paragraph>,
        origin: SourceSpan,
        section_origin: SourceSpan,
        syntax: DocumentSyntaxOrigin,
    ) -> Self {
        Self {
            paragraphs,
            origin,
            section_origin,
            syntax,
        }
    }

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
    content: InlineSequence,
    origin: SourceSpan,
    syntax: ParagraphSyntaxOrigin,
}

impl Paragraph {
    pub(crate) const fn new(
        content: InlineSequence,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Self {
        Self {
            content,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(self) -> (InlineSequence, SourceSpan, ParagraphSyntaxOrigin) {
        (self.content, self.origin, self.syntax)
    }
}
