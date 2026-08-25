use crate::source::{DocumentSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan};

use super::InlineSequence;

pub(crate) struct Document {
    section: Section,
    origin: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

impl Document {
    pub(crate) const fn new(
        section: Section,
        origin: SourceSpan,
        syntax: DocumentSyntaxOrigin,
    ) -> Self {
        Self {
            section,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(self) -> (Section, SourceSpan, DocumentSyntaxOrigin) {
        (self.section, self.origin, self.syntax)
    }
}

pub(crate) struct Section {
    blocks: Vec<Block>,
    origin: SourceSpan,
}

impl Section {
    pub(crate) const fn new(blocks: Vec<Block>, origin: SourceSpan) -> Self {
        Self { blocks, origin }
    }

    pub(crate) fn into_parts(self) -> (Vec<Block>, SourceSpan) {
        (self.blocks, self.origin)
    }
}

pub(crate) enum Block {
    Paragraph(Paragraph),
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
