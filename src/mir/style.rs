use crate::source::SourceSpan;

use super::{PropertyText, Twips};

pub(crate) struct WordStyleCatalog {
    includes_headings: bool,
    theme: Option<WordTheme>,
    paragraph_styles: Vec<WordParagraphStyle>,
}

impl WordStyleCatalog {
    pub(crate) const fn new(
        includes_headings: bool,
        theme: Option<WordTheme>,
        paragraph_styles: Vec<WordParagraphStyle>,
    ) -> Self {
        Self {
            includes_headings,
            theme,
            paragraph_styles,
        }
    }

    pub(crate) fn into_parts(self) -> (bool, Option<WordTheme>, Vec<WordParagraphStyle>) {
        (self.includes_headings, self.theme, self.paragraph_styles)
    }
}

pub(crate) struct WordTheme {
    major_font: PropertyText,
    minor_font: PropertyText,
    primary_color: WordColor,
    text_color: WordColor,
    origin: SourceSpan,
}

impl WordTheme {
    pub(crate) const fn new(
        major_font: PropertyText,
        minor_font: PropertyText,
        primary_color: WordColor,
        text_color: WordColor,
        origin: SourceSpan,
    ) -> Self {
        Self {
            major_font,
            minor_font,
            primary_color,
            text_color,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (PropertyText, PropertyText, WordColor, WordColor, SourceSpan) {
        (
            self.major_font,
            self.minor_font,
            self.primary_color,
            self.text_color,
            self.origin,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordColor(u32);

impl WordColor {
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

pub(crate) struct WordParagraphStyle {
    id: WordParagraphStyleId,
    name: String,
    based_on: WordParagraphStyleBase,
    properties: WordParagraphStyleProperties,
    origin: SourceSpan,
}

impl WordParagraphStyle {
    pub(crate) const fn new(
        id: WordParagraphStyleId,
        name: String,
        based_on: WordParagraphStyleBase,
        properties: WordParagraphStyleProperties,
        origin: SourceSpan,
    ) -> Self {
        Self {
            id,
            name,
            based_on,
            properties,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        WordParagraphStyleId,
        String,
        WordParagraphStyleBase,
        WordParagraphStyleProperties,
        SourceSpan,
    ) {
        (
            self.id,
            self.name,
            self.based_on,
            self.properties,
            self.origin,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordParagraphStyleBase {
    Normal,
}

pub(crate) struct WordParagraphStyleProperties {
    font: WordStyleFont,
    color: Option<WordColorIntent>,
    alignment: Option<WordParagraphAlignment>,
    spacing_before: Option<Twips>,
    spacing_after: Option<Twips>,
    keep_with_next: Option<bool>,
    keep_together: Option<bool>,
}
pub(crate) type WordParagraphStylePropertiesParts = (
    WordStyleFont,
    Option<WordColorIntent>,
    Option<WordParagraphAlignment>,
    Option<Twips>,
    Option<Twips>,
    Option<bool>,
    Option<bool>,
);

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

    pub(crate) fn into_parts(self) -> WordParagraphStylePropertiesParts {
        (
            self.font,
            self.color,
            self.alignment,
            self.spacing_before,
            self.spacing_after,
            self.keep_with_next,
            self.keep_together,
        )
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

#[derive(Default)]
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

    pub(crate) fn into_parts(self) -> WordStyleFontParts {
        (
            self.family,
            self.size,
            self.bold,
            self.italic,
            self.underline,
            self.baseline,
            self.strikethrough,
            self.emphasis_mark,
        )
    }
}

pub(crate) enum WordFontFamilyIntent {
    Literal(PropertyText),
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
    Rgb(WordColor),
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
