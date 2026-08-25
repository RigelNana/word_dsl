use super::{Text, Twips};

/// The paragraph styles required by a compiled document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordStyles {
    includes_headings: bool,
    paragraph_styles: Vec<WordParagraphStyle>,
}

impl WordStyles {
    pub(crate) const fn new(
        includes_headings: bool,
        paragraph_styles: Vec<WordParagraphStyle>,
    ) -> Self {
        Self {
            includes_headings,
            paragraph_styles,
        }
    }

    pub(crate) const fn includes_headings(&self) -> bool {
        self.includes_headings
    }

    pub(crate) fn paragraph_styles(&self) -> &[WordParagraphStyle] {
        &self.paragraph_styles
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordTheme {
    major_font: Text,
    minor_font: Text,
    primary_color: RgbColor,
    text_color: RgbColor,
}

impl WordTheme {
    pub(crate) const fn new(
        major_font: Text,
        minor_font: Text,
        primary_color: RgbColor,
        text_color: RgbColor,
    ) -> Self {
        Self {
            major_font,
            minor_font,
            primary_color,
            text_color,
        }
    }

    pub(crate) const fn major_font(&self) -> &Text {
        &self.major_font
    }

    pub(crate) const fn minor_font(&self) -> &Text {
        &self.minor_font
    }

    pub(crate) const fn primary_color(&self) -> RgbColor {
        self.primary_color
    }

    pub(crate) const fn text_color(&self) -> RgbColor {
        self.text_color
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RgbColor(u32);

impl RgbColor {
    pub(crate) const fn from_validated(value: u32) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct WordParagraphStyleId(u32);

impl WordParagraphStyleId {
    pub(crate) const fn from_validated(value: u32) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordParagraphStyle {
    id: WordParagraphStyleId,
    name: String,
    properties: WordParagraphStyleProperties,
}

impl WordParagraphStyle {
    pub(crate) const fn new(
        id: WordParagraphStyleId,
        name: String,
        properties: WordParagraphStyleProperties,
    ) -> Self {
        Self {
            id,
            name,
            properties,
        }
    }

    pub(crate) const fn id(&self) -> WordParagraphStyleId {
        self.id
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) const fn properties(&self) -> &WordParagraphStyleProperties {
        &self.properties
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordParagraphStyleProperties {
    font: WordStyleFont,
    color: Option<WordColorIntent>,
    alignment: Option<WordParagraphAlignment>,
    spacing_before: Option<Twips>,
    spacing_after: Option<Twips>,
    keep_with_next: Option<bool>,
    keep_together: Option<bool>,
}

impl WordParagraphStyleProperties {
    pub(crate) const fn new(
        font: WordStyleFont,
        color: Option<WordColorIntent>,
        alignment: Option<WordParagraphAlignment>,
        spacing_before: Option<Twips>,
        spacing_after: Option<Twips>,
        keep_with_next: Option<bool>,
        keep_together: Option<bool>,
    ) -> Self {
        Self {
            font,
            color,
            alignment,
            spacing_before,
            spacing_after,
            keep_with_next,
            keep_together,
        }
    }

    pub(crate) const fn font(&self) -> &WordStyleFont {
        &self.font
    }

    pub(crate) const fn color(&self) -> Option<WordColorIntent> {
        self.color
    }

    pub(crate) const fn alignment(&self) -> Option<WordParagraphAlignment> {
        self.alignment
    }

    pub(crate) const fn spacing_before(&self) -> Option<Twips> {
        self.spacing_before
    }

    pub(crate) const fn spacing_after(&self) -> Option<Twips> {
        self.spacing_after
    }

    pub(crate) const fn keeps_with_next(&self) -> Option<bool> {
        self.keep_with_next
    }

    pub(crate) const fn keeps_together(&self) -> Option<bool> {
        self.keep_together
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordUnderlineStyle {
    None,
    Single,
    Words,
    Double,
    Thick,
    Dotted,
    DottedHeavy,
    Dash,
    DashedHeavy,
    DashLong,
    DashLongHeavy,
    DotDash,
    DashDotHeavy,
    DotDotDash,
    DashDotDotHeavy,
    Wave,
    WavyHeavy,
    WavyDouble,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordBaselinePosition {
    Normal,
    Superscript,
    Subscript,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordEmphasisMark {
    None,
    Dot,
    Comma,
    Circle,
    UnderDot,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordStyleFont {
    family: Option<WordFontFamilyIntent>,
    size: Option<WordFontSize>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<WordUnderlineStyle>,
    baseline: Option<WordBaselinePosition>,
    strikethrough: Option<bool>,
    emphasis_mark: Option<WordEmphasisMark>,
}
pub(crate) type WordStyleFontParts = (
    Option<WordFontFamilyIntent>,
    Option<WordFontSize>,
    Option<bool>,
    Option<bool>,
    Option<WordUnderlineStyle>,
    Option<WordBaselinePosition>,
    Option<bool>,
    Option<WordEmphasisMark>,
);

impl WordStyleFont {
    pub(crate) fn new(parts: WordStyleFontParts) -> Self {
        let (family, size, bold, italic, underline, baseline, strikethrough, emphasis_mark) = parts;
        Self {
            family,
            size,
            bold,
            italic,
            underline,
            baseline,
            strikethrough,
            emphasis_mark,
        }
    }

    pub(crate) const fn family(&self) -> Option<&WordFontFamilyIntent> {
        self.family.as_ref()
    }

    pub(crate) const fn size(&self) -> Option<WordFontSize> {
        self.size
    }

    pub(crate) const fn bold(&self) -> Option<bool> {
        self.bold
    }

    pub(crate) const fn italic(&self) -> Option<bool> {
        self.italic
    }

    pub(crate) const fn underline(&self) -> Option<WordUnderlineStyle> {
        self.underline
    }

    pub(crate) const fn baseline(&self) -> Option<WordBaselinePosition> {
        self.baseline
    }

    pub(crate) const fn strikethrough(&self) -> Option<bool> {
        self.strikethrough
    }

    pub(crate) const fn emphasis_mark(&self) -> Option<WordEmphasisMark> {
        self.emphasis_mark
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum WordFontFamilyIntent {
    Literal(Text),
    ThemeMajor,
    ThemeMinor,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordFontSize(u16);

impl WordFontSize {
    pub(crate) const fn from_validated(half_points: u16) -> Self {
        Self(half_points)
    }

    pub(crate) const fn half_points(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordColorIntent {
    Rgb(RgbColor),
    ThemePrimary,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordParagraphAlignment {
    Left,
    Center,
    Right,
    Justified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BuiltinParagraphStyle {
    Heading(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ParagraphStyleReference {
    Builtin(BuiltinParagraphStyle),
    Custom(WordParagraphStyleId),
}
