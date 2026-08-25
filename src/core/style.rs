use crate::source::SourceSpan;

use super::{Length, TextFragment};

pub(crate) struct Theme {
    major_font: TextFragment,
    minor_font: TextFragment,
    primary_color: RgbColor,
    text_color: RgbColor,
    origin: SourceSpan,
}

impl Theme {
    pub(crate) const fn new(
        major_font: TextFragment,
        minor_font: TextFragment,
        primary_color: RgbColor,
        text_color: RgbColor,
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

    pub(crate) fn into_parts(self) -> (TextFragment, TextFragment, RgbColor, RgbColor, SourceSpan) {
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
pub(crate) struct RgbColor(u32);

impl RgbColor {
    pub(crate) const fn new(value: u32) -> Option<Self> {
        if value <= 0x00ff_ffff {
            Some(Self(value))
        } else {
            None
        }
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct ParagraphStyleId(u32);

impl ParagraphStyleId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

pub(crate) struct StyleCatalog {
    paragraph_styles: Vec<ParagraphStyle>,
}

impl StyleCatalog {
    pub(crate) const fn new(paragraph_styles: Vec<ParagraphStyle>) -> Self {
        Self { paragraph_styles }
    }

    pub(crate) fn into_paragraph_styles(self) -> Vec<ParagraphStyle> {
        self.paragraph_styles
    }
}

pub(crate) struct ParagraphStyle {
    name: String,
    based_on: ParagraphStyleBase,
    properties: ParagraphStyleProperties,
    origin: SourceSpan,
}

impl ParagraphStyle {
    pub(crate) const fn new(
        name: String,
        based_on: ParagraphStyleBase,
        properties: ParagraphStyleProperties,
        origin: SourceSpan,
    ) -> Self {
        Self {
            name,
            based_on,
            properties,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        String,
        ParagraphStyleBase,
        ParagraphStyleProperties,
        SourceSpan,
    ) {
        (self.name, self.based_on, self.properties, self.origin)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ParagraphStyleBase {
    Normal,
}

#[derive(Default)]
pub(crate) struct ParagraphStyleProperties {
    font: FontProperties,
    color: Option<ColorIntent>,
    alignment: Option<ParagraphAlignment>,
    spacing_before: Option<Length>,
    spacing_after: Option<Length>,
    keep_with_next: Option<bool>,
    keep_together: Option<bool>,
}

pub(crate) type ParagraphStylePropertiesParts = (
    FontProperties,
    Option<ColorIntent>,
    Option<ParagraphAlignment>,
    Option<Length>,
    Option<Length>,
    Option<bool>,
    Option<bool>,
);

impl ParagraphStyleProperties {
    pub(crate) const fn new(
        font: FontProperties,
        color: Option<ColorIntent>,
        alignment: Option<ParagraphAlignment>,
        spacing_before: Option<Length>,
        spacing_after: Option<Length>,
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

    pub(crate) fn into_parts(self) -> ParagraphStylePropertiesParts {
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
pub(crate) enum UnderlineStyle {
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
pub(crate) enum BaselinePosition {
    Normal,
    Superscript,
    Subscript,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EmphasisMark {
    None,
    Dot,
    Comma,
    Circle,
    UnderDot,
}

#[derive(Default)]
pub(crate) struct FontProperties {
    family: Option<FontFamilyIntent>,
    size: Option<FontSize>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<UnderlineStyle>,
    baseline: Option<BaselinePosition>,
    strikethrough: Option<bool>,
    emphasis_mark: Option<EmphasisMark>,
}
pub(crate) type FontPropertiesParts = (
    Option<FontFamilyIntent>,
    Option<FontSize>,
    Option<bool>,
    Option<bool>,
    Option<UnderlineStyle>,
    Option<BaselinePosition>,
    Option<bool>,
    Option<EmphasisMark>,
);

impl FontProperties {
    pub(crate) fn new(parts: FontPropertiesParts) -> Self {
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

    pub(crate) fn into_parts(self) -> FontPropertiesParts {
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

pub(crate) enum FontFamilyIntent {
    Literal(TextFragment),
    ThemeMajor,
    ThemeMinor,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FontSize(u16);

impl FontSize {
    pub(crate) const fn from_half_points(half_points: u16) -> Option<Self> {
        if half_points > 0 {
            Some(Self(half_points))
        } else {
            None
        }
    }

    pub(crate) const fn half_points(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ColorIntent {
    Rgb(RgbColor),
    ThemePrimary,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ParagraphAlignment {
    Left,
    Center,
    Right,
    Justified,
}
