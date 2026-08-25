use crate::source::{DocumentSyntaxOrigin, HeadingSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan};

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
    Heading(Heading),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OutlineLevel(u8);

impl OutlineLevel {
    pub(crate) const fn new(value: u8) -> Option<Self> {
        if value >= 1 && value <= 9 {
            Some(Self(value))
        } else {
            None
        }
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

pub(crate) struct Heading {
    level: OutlineLevel,
    content: InlineSequence,
    origin: SourceSpan,
    syntax: HeadingSyntaxOrigin,
}

impl Heading {
    pub(crate) const fn new(
        level: OutlineLevel,
        content: InlineSequence,
        origin: SourceSpan,
        syntax: HeadingSyntaxOrigin,
    ) -> Self {
        Self {
            level,
            content,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        OutlineLevel,
        InlineSequence,
        SourceSpan,
        HeadingSyntaxOrigin,
    ) {
        (self.level, self.content, self.origin, self.syntax)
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
