use crate::source::SourceSpan;

use super::{ParagraphFormat, TextFragment};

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

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct CharacterStyleId(u32);

impl CharacterStyleId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct TableStyleId(u32);

impl TableStyleId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

pub(crate) struct BuiltinParagraphStyleOverride {
    properties: ParagraphStyleProperties,
    origin: SourceSpan,
}

impl BuiltinParagraphStyleOverride {
    pub(crate) const fn new(properties: ParagraphStyleProperties, origin: SourceSpan) -> Self {
        Self { properties, origin }
    }

    pub(crate) fn into_parts(self) -> (ParagraphStyleProperties, SourceSpan) {
        (self.properties, self.origin)
    }
}

pub(crate) struct StyleCatalog {
    normal: Option<BuiltinParagraphStyleOverride>,
    headings: [Option<BuiltinParagraphStyleOverride>; 9],
    tocs: [Option<BuiltinParagraphStyleOverride>; 9],
    paragraph_styles: Vec<ParagraphStyle>,
    character_styles: Vec<CharacterStyle>,
}

impl StyleCatalog {
    pub(crate) const fn new(
        normal: Option<BuiltinParagraphStyleOverride>,
        headings: [Option<BuiltinParagraphStyleOverride>; 9],
        tocs: [Option<BuiltinParagraphStyleOverride>; 9],
        paragraph_styles: Vec<ParagraphStyle>,
        character_styles: Vec<CharacterStyle>,
    ) -> Self {
        Self {
            normal,
            headings,
            tocs,
            paragraph_styles,
            character_styles,
        }
    }

    #[allow(clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
        Option<BuiltinParagraphStyleOverride>,
        [Option<BuiltinParagraphStyleOverride>; 9],
        [Option<BuiltinParagraphStyleOverride>; 9],
        Vec<ParagraphStyle>,
        Vec<CharacterStyle>,
    ) {
        (
            self.normal,
            self.headings,
            self.tocs,
            self.paragraph_styles,
            self.character_styles,
        )
    }
}

/// A typed character style carrying exactly the character-formatting
/// properties of a paragraph style: `font` and `color`.
pub(crate) struct CharacterStyle {
    name: String,
    properties: CharacterStyleProperties,
    origin: SourceSpan,
}

impl CharacterStyle {
    pub(crate) const fn new(
        name: String,
        properties: CharacterStyleProperties,
        origin: SourceSpan,
    ) -> Self {
        Self {
            name,
            properties,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (String, CharacterStyleProperties, SourceSpan) {
        (self.name, self.properties, self.origin)
    }
}

#[derive(Default)]
pub(crate) struct CharacterStyleProperties {
    font: FontProperties,
    color: Option<ColorIntent>,
}

pub(crate) type CharacterStylePropertiesParts = (FontProperties, Option<ColorIntent>);

impl CharacterStyleProperties {
    pub(crate) const fn new(font: FontProperties, color: Option<ColorIntent>) -> Self {
        Self { font, color }
    }

    pub(crate) fn into_parts(self) -> CharacterStylePropertiesParts {
        (self.font, self.color)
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
    paragraph: ParagraphFormat,
}

pub(crate) type ParagraphStylePropertiesParts =
    (FontProperties, Option<ColorIntent>, ParagraphFormat);

impl ParagraphStyleProperties {
    pub(crate) const fn new(
        font: FontProperties,
        color: Option<ColorIntent>,
        paragraph: ParagraphFormat,
    ) -> Self {
        Self {
            font,
            color,
            paragraph,
        }
    }

    pub(crate) fn into_parts(self) -> ParagraphStylePropertiesParts {
        (self.font, self.color, self.paragraph)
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
    family: Option<FontFamilyPlan>,
    size: Option<FontSize>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<UnderlineStyle>,
    baseline: Option<BaselinePosition>,
    strikethrough: Option<bool>,
    emphasis_mark: Option<EmphasisMark>,
    scale: Option<FontScalePercent>,
    spacing: Option<CharSpacing>,
    position: Option<BaselineOffset>,
    double_strikethrough: Option<bool>,
    all_caps: Option<bool>,
    small_caps: Option<bool>,
    outline: Option<bool>,
    shadow: Option<bool>,
    emboss: Option<bool>,
    imprint: Option<bool>,
    hidden: Option<bool>,
    kerning: Option<Kerning>,
    underline_color: Option<UnderlineColor>,
    highlight: Option<HighlightColor>,
    fit_width: Option<FitWidth>,
}
pub(crate) type FontPropertiesParts = (
    Option<FontFamilyPlan>,
    Option<FontSize>,
    Option<bool>,
    Option<bool>,
    Option<UnderlineStyle>,
    Option<BaselinePosition>,
    Option<bool>,
    Option<EmphasisMark>,
    Option<FontScalePercent>,
    Option<CharSpacing>,
    Option<BaselineOffset>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<Kerning>,
    Option<UnderlineColor>,
    Option<HighlightColor>,
    Option<FitWidth>,
);

impl FontProperties {
    pub(crate) fn new(parts: FontPropertiesParts) -> Self {
        let (
            family,
            size,
            bold,
            italic,
            underline,
            baseline,
            strikethrough,
            emphasis_mark,
            scale,
            spacing,
            position,
            double_strikethrough,
            all_caps,
            small_caps,
            outline,
            shadow,
            emboss,
            imprint,
            hidden,
            kerning,
            underline_color,
            highlight,
            fit_width,
        ) = parts;
        Self {
            family,
            size,
            bold,
            italic,
            underline,
            baseline,
            strikethrough,
            emphasis_mark,
            scale,
            spacing,
            position,
            double_strikethrough,
            all_caps,
            small_caps,
            outline,
            shadow,
            emboss,
            imprint,
            hidden,
            kerning,
            underline_color,
            highlight,
            fit_width,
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
            self.scale,
            self.spacing,
            self.position,
            self.double_strikethrough,
            self.all_caps,
            self.small_caps,
            self.outline,
            self.shadow,
            self.emboss,
            self.imprint,
            self.hidden,
            self.kerning,
            self.underline_color,
            self.highlight,
            self.fit_width,
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum FontFamilyIntent {
    Literal(TextFragment),
    ThemeMajor,
    ThemeMinor,
}

/// A validated per-script font-family plan carrying at least one slot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FontFamilyPlan {
    ascii: Option<FontFamilyIntent>,
    high_ansi: Option<FontFamilyIntent>,
    east_asia: Option<FontFamilyIntent>,
    complex_script: Option<FontFamilyIntent>,
}

pub(crate) type FontFamilyPlanParts = (
    Option<FontFamilyIntent>,
    Option<FontFamilyIntent>,
    Option<FontFamilyIntent>,
    Option<FontFamilyIntent>,
);

impl FontFamilyPlan {
    /// Creates a plan, returning `None` when every slot is empty.
    pub(crate) fn new(parts: FontFamilyPlanParts) -> Option<Self> {
        let (ascii, high_ansi, east_asia, complex_script) = parts;
        if ascii.is_none() && high_ansi.is_none() && east_asia.is_none() && complex_script.is_none()
        {
            return None;
        }
        Some(Self {
            ascii,
            high_ansi,
            east_asia,
            complex_script,
        })
    }

    pub(crate) fn into_parts(self) -> FontFamilyPlanParts {
        (
            self.ascii,
            self.high_ansi,
            self.east_asia,
            self.complex_script,
        )
    }
}

/// A validated horizontal character scale in whole percent (1 through 600).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FontScalePercent(u16);

impl FontScalePercent {
    pub(crate) const fn from_percent(percent: u16) -> Option<Self> {
        if percent >= 1 && percent <= 600 {
            Some(Self(percent))
        } else {
            None
        }
    }

    pub(crate) const fn percent(self) -> u16 {
        self.0
    }
}

/// A validated signed character spacing in twips from -31680 through 31680.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CharSpacing(i16);

impl CharSpacing {
    pub(crate) const fn from_twips(twips: i16) -> Option<Self> {
        if twips >= -31_680 && twips <= 31_680 {
            Some(Self(twips))
        } else {
            None
        }
    }

    pub(crate) const fn twips(self) -> i16 {
        self.0
    }
}

/// A validated signed baseline offset in half-points.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BaselineOffset(i16);

impl BaselineOffset {
    pub(crate) const fn from_half_points(half_points: i16) -> Self {
        Self(half_points)
    }

    pub(crate) const fn half_points(self) -> i16 {
        self.0
    }
}

/// A validated kerning threshold in half-points from 0 through 3277.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Kerning(u16);

impl Kerning {
    pub(crate) const fn from_half_points(half_points: u16) -> Option<Self> {
        if half_points <= 3277 {
            Some(Self(half_points))
        } else {
            None
        }
    }

    pub(crate) const fn half_points(self) -> u16 {
        self.0
    }
}

/// The color of an explicit underline, merged onto the `w:u` element.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UnderlineColor {
    Auto,
    Rgb(RgbColor),
}

/// A validated `ST_HighlightColor` value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HighlightColor {
    None,
    Black,
    Blue,
    Cyan,
    Green,
    Magenta,
    Red,
    Yellow,
    White,
    DarkBlue,
    DarkCyan,
    DarkGreen,
    DarkMagenta,
    DarkRed,
    DarkYellow,
    DarkGray,
    LightGray,
}

/// A validated positive fit-text target width in twips from 1 through 31680.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FitWidth(u32);

impl FitWidth {
    pub(crate) const fn from_twips(twips: u32) -> Option<Self> {
        if twips >= 1 && twips <= 31_680 {
            Some(Self(twips))
        } else {
            None
        }
    }

    pub(crate) const fn twips(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FontSize(u16);

impl FontSize {
    /// Accepts the `ST_HpsMeasure` range of 2 through 3277 half-points.
    pub(crate) const fn from_half_points(half_points: u16) -> Option<Self> {
        if half_points >= 2 && half_points <= 3277 {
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
    Distributed,
}
