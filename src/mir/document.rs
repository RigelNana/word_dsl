use crate::source::{DocumentSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan};

use super::{NumberingCatalog, NumberingReference, Run};

pub(crate) struct Document {
    section: Section,
    styles: WordStyleCatalog,
    numbering: NumberingCatalog,
    origin: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

impl Document {
    pub(crate) const fn new(
        section: Section,
        styles: WordStyleCatalog,
        numbering: NumberingCatalog,
        origin: SourceSpan,
        syntax: DocumentSyntaxOrigin,
    ) -> Self {
        Self {
            section,
            styles,
            numbering,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Section,
        WordStyleCatalog,
        NumberingCatalog,
        SourceSpan,
        DocumentSyntaxOrigin,
    ) {
        (
            self.section,
            self.styles,
            self.numbering,
            self.origin,
            self.syntax,
        )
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordStyleCatalog {
    includes_headings: bool,
}

impl WordStyleCatalog {
    pub(crate) const fn new(includes_headings: bool) -> Self {
        Self { includes_headings }
    }

    pub(crate) const fn includes_headings(self) -> bool {
        self.includes_headings
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BuiltinParagraphStyle {
    Heading(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordOutlineLevel(u8);

impl WordOutlineLevel {
    pub(crate) const fn from_heading_level(level: u8) -> Self {
        Self(level - 1)
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphProperties {
    style: Option<BuiltinParagraphStyle>,
    outline_level: Option<WordOutlineLevel>,
    numbering: Option<NumberingReference>,
    keep_with_next: bool,
    keep_together: bool,
}

impl ParagraphProperties {
    pub(crate) const fn heading(level: u8) -> Self {
        Self {
            style: Some(BuiltinParagraphStyle::Heading(level)),
            outline_level: Some(WordOutlineLevel::from_heading_level(level)),
            numbering: None,
            keep_with_next: true,
            keep_together: true,
        }
    }

    pub(crate) const fn numbered(numbering: NumberingReference) -> Self {
        Self {
            style: None,
            outline_level: None,
            numbering: Some(numbering),
            keep_with_next: false,
            keep_together: false,
        }
    }

    pub(crate) const fn style(self) -> Option<BuiltinParagraphStyle> {
        self.style
    }

    pub(crate) const fn outline_level(self) -> Option<WordOutlineLevel> {
        self.outline_level
    }

    pub(crate) const fn numbering(self) -> Option<NumberingReference> {
        self.numbering
    }

    pub(crate) const fn keeps_with_next(self) -> bool {
        self.keep_with_next
    }

    pub(crate) const fn keeps_together(self) -> bool {
        self.keep_together
    }
}

pub(crate) struct Paragraph {
    runs: Vec<Run>,
    properties: ParagraphProperties,
    origin: SourceSpan,
    syntax: ParagraphSyntaxOrigin,
}

impl Paragraph {
    pub(crate) const fn new(
        runs: Vec<Run>,
        properties: ParagraphProperties,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Self {
        Self {
            runs,
            properties,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<Run>,
        ParagraphProperties,
        SourceSpan,
        ParagraphSyntaxOrigin,
    ) {
        (self.runs, self.properties, self.origin, self.syntax)
    }
}
