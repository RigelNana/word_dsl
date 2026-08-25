use crate::source::{ParagraphSyntaxOrigin, SourceSpan};

use super::Text;

/// A validated WordprocessingML text run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Run {
    text: Text,
    properties: RunProperties,
    origin: Option<SourceSpan>,
}

impl Run {
    /// Creates a run with default character properties.
    pub const fn new(text: Text) -> Self {
        Self {
            text,
            properties: RunProperties::new(),
            origin: None,
        }
    }

    pub(crate) const fn from_source(text: Text, origin: Option<SourceSpan>) -> Self {
        Self {
            text,
            properties: RunProperties::new(),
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

    /// Returns the originating DSL range for compiler-generated runs.
    pub const fn origin(&self) -> Option<SourceSpan> {
        self.origin
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct RunProperties {
    bold: bool,
    italic: bool,
}

impl RunProperties {
    const fn new() -> Self {
        Self {
            bold: false,
            italic: false,
        }
    }
}

/// A Word paragraph containing validated text runs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Paragraph {
    runs: Vec<Run>,
    origin: Option<ParagraphSourceOrigin>,
}

impl Paragraph {
    /// Creates a paragraph containing one default-formatted run.
    pub fn new(text: Text) -> Self {
        Self {
            runs: vec![Run::new(text)],
            origin: None,
        }
    }

    /// Creates a paragraph from runs in document order.
    pub const fn from_runs(runs: Vec<Run>) -> Self {
        Self { runs, origin: None }
    }

    pub(crate) const fn from_source(
        runs: Vec<Run>,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Self {
        Self {
            runs,
            origin: Some(ParagraphSourceOrigin {
                span: origin,
                syntax,
            }),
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
