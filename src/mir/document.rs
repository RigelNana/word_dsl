use crate::source::{DocumentSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan};

use super::Run;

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
    body: Story,
    origin: SourceSpan,
}

impl Section {
    pub(crate) const fn new(body: Story, origin: SourceSpan) -> Self {
        Self { body, origin }
    }

    pub(crate) fn into_parts(self) -> (Story, SourceSpan) {
        (self.body, self.origin)
    }
}

pub(crate) struct Story {
    paragraphs: Vec<Paragraph>,
}

impl Story {
    pub(crate) const fn new(paragraphs: Vec<Paragraph>) -> Self {
        Self { paragraphs }
    }

    pub(crate) fn into_paragraphs(self) -> Vec<Paragraph> {
        self.paragraphs
    }
}

pub(crate) struct Paragraph {
    runs: Vec<Run>,
    origin: SourceSpan,
    syntax: ParagraphSyntaxOrigin,
}

impl Paragraph {
    pub(crate) const fn new(
        runs: Vec<Run>,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Self {
        Self {
            runs,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(self) -> (Vec<Run>, SourceSpan, ParagraphSyntaxOrigin) {
        (self.runs, self.origin, self.syntax)
    }
}
