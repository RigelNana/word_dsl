use crate::source::{ParagraphSyntaxOrigin, SourceSpan};

use super::{
    InlineImage, NoteReference, NumberingReference, ParagraphStyleReference, RangeMarker,
    SectionProperties, Text, WordCharacterStyleId, WordCharacterStyleProperties, WordField,
    WordMath, WordParagraphFormat,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordBreakClear {
    None,
    Left,
    Right,
    All,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordBreak {
    TextWrapping(Option<WordBreakClear>),
    Page,
    Column,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordSymbol {
    font: Text,
    char_code: u16,
}

impl WordSymbol {
    pub(crate) const fn new(font: Text, char_code: u16) -> Self {
        Self { font, char_code }
    }

    pub(crate) const fn font(&self) -> &Text {
        &self.font
    }

    pub(crate) fn char_hex(&self) -> String {
        format!("{:04X}", self.char_code)
    }
}

/// A validated WordprocessingML text run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Run {
    text: Text,
    properties: RunProperties,
    field: Option<WordField>,
    note_reference: Option<NoteReference>,
    line_break: Option<WordBreak>,
    tab: bool,
    symbol: Option<WordSymbol>,
    drawing: Option<InlineImage>,
    math: Option<WordMath>,
    origin: Option<SourceSpan>,
}

impl Run {
    /// Creates a run with default character properties.
    pub const fn new(text: Text) -> Self {
        Self {
            text,
            properties: RunProperties::new(),
            field: None,
            note_reference: None,
            line_break: None,
            tab: false,
            symbol: None,
            drawing: None,
            math: None,
            origin: None,
        }
    }

    pub(crate) const fn from_source(text: Text, origin: Option<SourceSpan>) -> Self {
        Self {
            text,
            properties: RunProperties::new(),
            origin,
            field: None,
            note_reference: None,
            line_break: None,
            tab: false,
            symbol: None,
            drawing: None,
            math: None,
        }
    }

    pub(crate) const fn from_field(field: WordField, origin: Option<SourceSpan>) -> Self {
        Self {
            text: Text::empty(),
            properties: RunProperties::new(),
            field: Some(field),
            note_reference: None,
            line_break: None,
            tab: false,
            symbol: None,
            drawing: None,
            math: None,
            origin,
        }
    }

    pub(crate) const fn from_note_reference(
        reference: NoteReference,
        origin: Option<SourceSpan>,
    ) -> Self {
        Self {
            text: Text::empty(),
            properties: RunProperties::new(),
            field: None,
            note_reference: Some(reference),
            line_break: None,
            tab: false,
            symbol: None,
            drawing: None,
            math: None,
            origin,
        }
    }

    pub(crate) const fn from_break(line_break: WordBreak, origin: Option<SourceSpan>) -> Self {
        Self {
            text: Text::empty(),
            properties: RunProperties::new(),
            field: None,
            note_reference: None,
            line_break: Some(line_break),
            tab: false,
            symbol: None,
            drawing: None,
            math: None,
            origin,
        }
    }

    pub(crate) const fn from_tab(origin: Option<SourceSpan>) -> Self {
        Self {
            text: Text::empty(),
            properties: RunProperties::new(),
            field: None,
            note_reference: None,
            line_break: None,
            tab: true,
            symbol: None,
            drawing: None,
            math: None,
            origin,
        }
    }

    pub(crate) const fn from_symbol(symbol: WordSymbol, origin: Option<SourceSpan>) -> Self {
        Self {
            text: Text::empty(),
            properties: RunProperties::new(),
            field: None,
            note_reference: None,
            line_break: None,
            tab: false,
            symbol: Some(symbol),
            drawing: None,
            math: None,
            origin,
        }
    }

    pub(crate) const fn from_drawing(drawing: InlineImage, origin: Option<SourceSpan>) -> Self {
        Self {
            text: Text::empty(),
            properties: RunProperties::new(),
            field: None,
            note_reference: None,
            line_break: None,
            tab: false,
            symbol: None,
            drawing: Some(drawing),
            math: None,
            origin,
        }
    }

    pub(crate) const fn from_math(math: WordMath, origin: Option<SourceSpan>) -> Self {
        Self {
            text: Text::empty(),
            properties: RunProperties::new(),
            field: None,
            note_reference: None,
            line_break: None,
            tab: false,
            symbol: None,
            drawing: None,
            math: Some(math),
            origin,
        }
    }

    /// Enables bold formatting for this run.
    #[must_use]
    pub const fn with_bold(mut self) -> Self {
        self.properties.direct.set_bold();
        self
    }

    /// Enables italic formatting for this run.
    #[must_use]
    pub const fn with_italic(mut self) -> Self {
        self.properties.direct.set_italic();
        self
    }

    /// Enables single underline formatting for this run.
    #[must_use]
    pub const fn with_underline(mut self) -> Self {
        self.properties.direct.set_underline();
        self
    }

    /// Raises this run above the normal baseline.
    #[must_use]
    pub const fn with_superscript(mut self) -> Self {
        self.properties.direct.set_superscript();
        self
    }

    /// Lowers this run below the normal baseline.
    #[must_use]
    pub const fn with_subscript(mut self) -> Self {
        self.properties.direct.set_subscript();
        self
    }

    /// Enables single strikethrough formatting for this run.
    #[must_use]
    pub const fn with_strikethrough(mut self) -> Self {
        self.properties.direct.set_strikethrough();
        self
    }

    pub(crate) fn with_formatting(
        mut self,
        character_style: Option<WordCharacterStyleId>,
        direct: WordCharacterStyleProperties,
    ) -> Self {
        self.properties.character_style = character_style;
        self.properties.direct = direct;
        self
    }

    /// Returns the validated run text.
    pub const fn text(&self) -> &Text {
        &self.text
    }

    /// Returns whether bold formatting is enabled.
    pub const fn is_bold(&self) -> bool {
        self.properties.direct.is_bold()
    }

    /// Returns whether italic formatting is enabled.
    pub const fn is_italic(&self) -> bool {
        self.properties.direct.is_italic()
    }

    /// Returns whether single underline formatting is enabled.
    pub const fn is_underlined(&self) -> bool {
        self.properties.direct.is_underlined()
    }

    /// Returns whether this run is superscript.
    pub const fn is_superscript(&self) -> bool {
        self.properties.direct.is_superscript()
    }

    /// Returns whether this run is subscript.
    pub const fn is_subscript(&self) -> bool {
        self.properties.direct.is_subscript()
    }

    /// Returns whether single strikethrough formatting is enabled.
    pub const fn is_strikethrough(&self) -> bool {
        self.properties.direct.is_strikethrough()
    }

    /// Returns the character style applied to this run.
    pub(crate) const fn character_style(&self) -> Option<WordCharacterStyleId> {
        self.properties.character_style
    }

    pub(crate) const fn direct_properties(&self) -> &WordCharacterStyleProperties {
        &self.properties.direct
    }

    /// Returns the originating DSL range for compiler-generated runs.
    pub const fn origin(&self) -> Option<SourceSpan> {
        self.origin
    }
    pub(crate) const fn field(&self) -> Option<&WordField> {
        self.field.as_ref()
    }
    pub(crate) const fn note_reference(&self) -> Option<NoteReference> {
        self.note_reference
    }
    pub(crate) const fn line_break(&self) -> Option<WordBreak> {
        self.line_break
    }
    pub(crate) const fn is_tab(&self) -> bool {
        self.tab
    }
    pub(crate) const fn symbol(&self) -> Option<&WordSymbol> {
        self.symbol.as_ref()
    }
    pub(crate) const fn drawing(&self) -> Option<&InlineImage> {
        self.drawing.as_ref()
    }
    pub(crate) const fn math(&self) -> Option<&WordMath> {
        self.math.as_ref()
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct RunProperties {
    direct: WordCharacterStyleProperties,
    character_style: Option<WordCharacterStyleId>,
}

impl RunProperties {
    const fn new() -> Self {
        Self {
            direct: WordCharacterStyleProperties::empty(),
            character_style: None,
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ParagraphProperties {
    style: Option<ParagraphStyleReference>,
    outline_level: Option<WordOutlineLevel>,
    numbering: Option<NumberingReference>,
    direct: WordParagraphFormat,
    section: Option<SectionProperties>,
}

impl ParagraphProperties {
    const fn new() -> Self {
        Self {
            style: None,
            outline_level: None,
            numbering: None,
            direct: WordParagraphFormat::empty(),
            section: None,
        }
    }

    pub(crate) const fn from_lowered(
        style: Option<ParagraphStyleReference>,
        outline_level: Option<WordOutlineLevel>,
        numbering: Option<NumberingReference>,
        direct: WordParagraphFormat,
    ) -> Self {
        Self {
            style,
            outline_level,
            numbering,
            direct,
            section: None,
        }
    }

    pub(crate) const fn style(&self) -> Option<ParagraphStyleReference> {
        self.style
    }

    pub(crate) const fn outline_level(&self) -> Option<WordOutlineLevel> {
        self.outline_level
    }

    pub(crate) const fn numbering(&self) -> Option<NumberingReference> {
        self.numbering
    }

    pub(crate) const fn direct(&self) -> &WordParagraphFormat {
        &self.direct
    }

    pub(crate) const fn section(&self) -> Option<SectionProperties> {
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
    range_markers: Vec<RangeMarker>,
    properties: ParagraphProperties,
    origin: Option<ParagraphSourceOrigin>,
}

impl Paragraph {
    /// Creates a paragraph containing one default-formatted run.
    pub fn new(text: Text) -> Self {
        Self {
            runs: vec![Run::new(text)],
            range_markers: Vec::new(),
            properties: ParagraphProperties::new(),
            origin: None,
        }
    }

    /// Creates a paragraph from runs in document order.
    pub const fn from_runs(runs: Vec<Run>) -> Self {
        Self {
            runs,
            range_markers: Vec::new(),
            properties: ParagraphProperties::new(),
            origin: None,
        }
    }

    pub(crate) const fn from_source(
        runs: Vec<Run>,
        range_markers: Vec<RangeMarker>,
        properties: ParagraphProperties,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Self {
        Self {
            runs,
            range_markers,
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
            range_markers: Vec::new(),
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
    pub(crate) fn range_markers(&self) -> &[RangeMarker] {
        &self.range_markers
    }

    pub(crate) const fn properties(&self) -> &ParagraphProperties {
        &self.properties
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
