use crate::source::{ParagraphSyntaxOrigin, SourceSpan};

use super::{
    NumberingReference, ParagraphStyleReference, SectionProperties, Text, WordBaselinePosition,
    WordField,
};

/// A validated WordprocessingML text run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Run {
    text: Text,
    properties: RunProperties,
    field: Option<WordField>,
    origin: Option<SourceSpan>,
}

impl Run {
    /// Creates a run with default character properties.
    pub const fn new(text: Text) -> Self {
        Self {
            text,
            properties: RunProperties::new(),
            field: None,
            origin: None,
        }
    }

    pub(crate) const fn from_source(text: Text, origin: Option<SourceSpan>) -> Self {
        Self {
            text,
            properties: RunProperties::new(),
            origin,
            field: None,
        }
    }

    pub(crate) const fn from_field(field: WordField, origin: Option<SourceSpan>) -> Self {
        Self {
            text: Text::empty(),
            properties: RunProperties::new(),
            field: Some(field),
            origin,
        }
    }

    /// Enables bold formatting for this run.
    #[must_use]
    pub const fn with_bold(mut self) -> Self {
        self.properties.bold = true;
        self
    }

    /// Enables italic formatting for this run.
    #[must_use]
    pub const fn with_italic(mut self) -> Self {
        self.properties.italic = true;
        self
    }

    /// Enables single underline formatting for this run.
    #[must_use]
    pub const fn with_underline(mut self) -> Self {
        self.properties.underline = true;
        self
    }

    /// Raises this run above the normal baseline.
    #[must_use]
    pub const fn with_superscript(mut self) -> Self {
        self.properties.baseline = Some(WordBaselinePosition::Superscript);
        self
    }

    /// Lowers this run below the normal baseline.
    #[must_use]
    pub const fn with_subscript(mut self) -> Self {
        self.properties.baseline = Some(WordBaselinePosition::Subscript);
        self
    }

    /// Enables single strikethrough formatting for this run.
    #[must_use]
    pub const fn with_strikethrough(mut self) -> Self {
        self.properties.strikethrough = true;
        self
    }

    /// Returns the validated run text.
    pub const fn text(&self) -> &Text {
        &self.text
    }

    /// Returns whether bold formatting is enabled.
    pub const fn is_bold(&self) -> bool {
        self.properties.bold
    }

    /// Returns whether italic formatting is enabled.
    pub const fn is_italic(&self) -> bool {
        self.properties.italic
    }

    /// Returns whether single underline formatting is enabled.
    pub const fn is_underlined(&self) -> bool {
        self.properties.underline
    }

    /// Returns whether this run is superscript.
    pub const fn is_superscript(&self) -> bool {
        matches!(
            self.properties.baseline,
            Some(WordBaselinePosition::Superscript)
        )
    }

    /// Returns whether this run is subscript.
    pub const fn is_subscript(&self) -> bool {
        matches!(
            self.properties.baseline,
            Some(WordBaselinePosition::Subscript)
        )
    }

    /// Returns whether single strikethrough formatting is enabled.
    pub const fn is_strikethrough(&self) -> bool {
        self.properties.strikethrough
    }

    /// Returns the originating DSL range for compiler-generated runs.
    pub const fn origin(&self) -> Option<SourceSpan> {
        self.origin
    }
    pub(crate) const fn field(&self) -> Option<&WordField> {
        self.field.as_ref()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct RunProperties {
    bold: bool,
    italic: bool,
    underline: bool,
    baseline: Option<WordBaselinePosition>,
    strikethrough: bool,
}

impl RunProperties {
    const fn new() -> Self {
        Self {
            bold: false,
            italic: false,
            underline: false,
            baseline: None,
            strikethrough: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordOutlineLevel(u8);

impl WordOutlineLevel {
    pub(crate) const fn from_validated(value: u8) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphProperties {
    style: Option<ParagraphStyleReference>,
    outline_level: Option<WordOutlineLevel>,
    numbering: Option<NumberingReference>,
    keep_with_next: bool,
    keep_together: bool,
    section: Option<SectionProperties>,
}

impl ParagraphProperties {
    const fn new() -> Self {
        Self {
            style: None,
            outline_level: None,
            numbering: None,
            keep_with_next: false,
            keep_together: false,
            section: None,
        }
    }

    pub(crate) const fn from_lowered(
        style: Option<ParagraphStyleReference>,
        outline_level: Option<WordOutlineLevel>,
        numbering: Option<NumberingReference>,
        keep_with_next: bool,
        keep_together: bool,
    ) -> Self {
        Self {
            style,
            outline_level,
            numbering,
            keep_with_next,
            keep_together,
            section: None,
        }
    }

    pub(crate) const fn style(self) -> Option<ParagraphStyleReference> {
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
    pub(crate) const fn section(self) -> Option<SectionProperties> {
        self.section
    }

    pub(crate) const fn with_section(mut self, section: SectionProperties) -> Self {
        self.section = Some(section);
        self
    }
}

/// A Word paragraph containing validated text runs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Paragraph {
    runs: Vec<Run>,
    properties: ParagraphProperties,
    origin: Option<ParagraphSourceOrigin>,
}

impl Paragraph {
    /// Creates a paragraph containing one default-formatted run.
    pub fn new(text: Text) -> Self {
        Self {
            runs: vec![Run::new(text)],
            properties: ParagraphProperties::new(),
            origin: None,
        }
    }

    /// Creates a paragraph from runs in document order.
    pub const fn from_runs(runs: Vec<Run>) -> Self {
        Self {
            runs,
            properties: ParagraphProperties::new(),
            origin: None,
        }
    }

    pub(crate) const fn from_source(
        runs: Vec<Run>,
        properties: ParagraphProperties,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Self {
        Self {
            runs,
            properties,
            origin: Some(ParagraphSourceOrigin {
                span: origin,
                syntax,
            }),
        }
    }
    pub(crate) fn with_section_properties(mut self, section: SectionProperties) -> Self {
        self.properties = self.properties.with_section(section);
        self
    }

    pub(crate) fn generated_section_boundary(section: SectionProperties) -> Self {
        Self {
            runs: vec![Run::new(Text::empty())],
            properties: ParagraphProperties::new().with_section(section),
            origin: None,
        }
    }

    /// Appends a run while preserving document order.
    #[must_use]
    pub fn with_run(mut self, run: Run) -> Self {
        self.runs.push(run);
        self
    }

    /// Returns runs in document order.
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    pub(crate) const fn properties(&self) -> ParagraphProperties {
        self.properties
    }

    /// Returns the originating DSL range for compiler-generated paragraphs.
    pub const fn origin(&self) -> Option<SourceSpan> {
        match self.origin {
            Some(origin) => Some(origin.span),
            None => None,
        }
    }

    /// Returns whether this paragraph was desugared from prose lines.
    pub const fn source_was_prose(&self) -> bool {
        matches!(
            self.origin,
            Some(ParagraphSourceOrigin {
                syntax: ParagraphSyntaxOrigin::Prose { .. },
                ..
            })
        )
    }

    /// Returns the number of prose lines folded into this paragraph.
    pub const fn source_line_count(&self) -> Option<u32> {
        match self.origin {
            Some(ParagraphSourceOrigin {
                syntax: ParagraphSyntaxOrigin::Prose { line_count, .. },
                ..
            }) => Some(line_count),
            _ => None,
        }
    }

    /// Returns how many folded prose lines used a leading escape.
    pub const fn escaped_source_line_count(&self) -> Option<u32> {
        match self.origin {
            Some(ParagraphSourceOrigin {
                syntax:
                    ParagraphSyntaxOrigin::Prose {
                        escaped_line_count, ..
                    },
                ..
            }) => Some(escaped_line_count),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ParagraphSourceOrigin {
    span: SourceSpan,
    syntax: ParagraphSyntaxOrigin,
}
