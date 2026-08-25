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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OutlineLevel(u8);

impl OutlineLevel {
    pub(crate) const fn from_validated(value: u8) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ParagraphRole {
    Body,
    Heading(OutlineLevel),
}

pub(crate) struct Paragraph {
    content: InlineSequence,
    role: ParagraphRole,
    origin: SourceSpan,
    syntax: ParagraphSyntaxOrigin,
}

impl Paragraph {
    pub(crate) const fn new(
        content: InlineSequence,
        role: ParagraphRole,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Self {
        Self {
            content,
            role,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        InlineSequence,
        ParagraphRole,
        SourceSpan,
        ParagraphSyntaxOrigin,
    ) {
        (self.content, self.role, self.origin, self.syntax)
    }
}
