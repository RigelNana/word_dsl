use crate::source::SourceSpan;

use super::{HeadingNumberingBinding, PropertyText, WordParagraphFormat};

pub(crate) struct WordBuiltinParagraphStyleOverride {
    properties: WordParagraphStyleProperties,
    origin: SourceSpan,
}

impl WordBuiltinParagraphStyleOverride {
    pub(crate) const fn new(properties: WordParagraphStyleProperties, origin: SourceSpan) -> Self {
        Self { properties, origin }
    }

    pub(crate) fn into_parts(self) -> (WordParagraphStyleProperties, SourceSpan) {
        (self.properties, self.origin)
    }
}

pub(crate) struct WordStyleCatalog {
    includes_headings: bool,
    heading_numbering: Option<HeadingNumberingBinding>,
    theme: Option<WordTheme>,
    normal_style: Option<WordBuiltinParagraphStyleOverride>,
    heading_styles: [Option<WordBuiltinParagraphStyleOverride>; 9],
    toc_styles: [Option<WordBuiltinParagraphStyleOverride>; 9],
    paragraph_styles: Vec<WordParagraphStyle>,
    character_styles: Vec<WordCharacterStyle>,
}

impl WordStyleCatalog {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        includes_headings: bool,
        heading_numbering: Option<HeadingNumberingBinding>,
        theme: Option<WordTheme>,
        normal_style: Option<WordBuiltinParagraphStyleOverride>,
        heading_styles: [Option<WordBuiltinParagraphStyleOverride>; 9],
        toc_styles: [Option<WordBuiltinParagraphStyleOverride>; 9],
        paragraph_styles: Vec<WordParagraphStyle>,
        character_styles: Vec<WordCharacterStyle>,
    ) -> Self {
        Self {
            includes_headings,
            heading_numbering,
            theme,
            normal_style,
            heading_styles,
            toc_styles,
            paragraph_styles,
            character_styles,
        }
    }

    #[allow(clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
        bool,
        Option<HeadingNumberingBinding>,
        Option<WordTheme>,
        Option<WordBuiltinParagraphStyleOverride>,
        [Option<WordBuiltinParagraphStyleOverride>; 9],
        [Option<WordBuiltinParagraphStyleOverride>; 9],
        Vec<WordParagraphStyle>,
        Vec<WordCharacterStyle>,
    ) {
        (
            self.includes_headings,
            self.heading_numbering,
            self.theme,
            self.normal_style,
            self.heading_styles,
            self.toc_styles,
            self.paragraph_styles,
            self.character_styles,
        )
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

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct WordCharacterStyleId(u32);

impl WordCharacterStyleId {
    pub(crate) const fn from_validated(value: u32) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

/// A typed character style carrying exactly the character-formatting
/// properties of a paragraph style: `font` and `color`.
pub(crate) struct WordCharacterStyle {
    id: WordCharacterStyleId,
    name: String,
    properties: WordCharacterStyleProperties,
    origin: SourceSpan,
}

impl WordCharacterStyle {
    pub(crate) const fn new(
        id: WordCharacterStyleId,
        name: String,
        properties: WordCharacterStyleProperties,
        origin: SourceSpan,
    ) -> Self {
        Self {
            id,
            name,
            properties,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        WordCharacterStyleId,
        String,
        WordCharacterStyleProperties,
        SourceSpan,
    ) {
        (self.id, self.name, self.properties, self.origin)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordCharacterStyleProperties {
    font: WordStyleFont,
    color: Option<WordColorIntent>,
}

pub(crate) type WordCharacterStylePropertiesParts = (WordStyleFont, Option<WordColorIntent>);

impl WordCharacterStyleProperties {
    pub(crate) const fn new(font: WordStyleFont, color: Option<WordColorIntent>) -> Self {
        Self { font, color }
    }

    pub(crate) fn into_parts(self) -> WordCharacterStylePropertiesParts {
        (self.font, self.color)
    }

    pub(crate) fn overlay(&mut self, overlay: Self) {
        self.font.overlay(overlay.font);
        if overlay.color.is_some() {
            self.color = overlay.color;
        }
    }

    pub(crate) const fn assign_fit_text_id(&mut self, id: u32) -> bool {
        if let Some(fit_text) = self.font.fit_text.as_mut() {
            fit_text.id = Some(id);
            true
        } else {
            false
        }
    }

    pub(crate) const fn with_bold(mut self) -> Self {
        self.font.bold = Some(true);
        self
    }

    pub(crate) const fn with_italic(mut self) -> Self {
        self.font.italic = Some(true);
        self
    }

    pub(crate) const fn with_underline(mut self) -> Self {
        self.font.underline = Some(WordUnderlineStyle::Single);
        self
    }

    pub(crate) const fn with_superscript(mut self) -> Self {
        self.font.baseline = Some(WordBaselinePosition::Superscript);
        self
    }

    pub(crate) const fn with_subscript(mut self) -> Self {
        self.font.baseline = Some(WordBaselinePosition::Subscript);
        self
    }

    pub(crate) const fn with_strikethrough(mut self) -> Self {
        self.font.strikethrough = Some(true);
        self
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
    paragraph: WordParagraphFormat,
}
pub(crate) type WordParagraphStylePropertiesParts =
    (WordStyleFont, Option<WordColorIntent>, WordParagraphFormat);

impl WordParagraphStyleProperties {
    pub(crate) const fn new(
        font: WordStyleFont,
        color: Option<WordColorIntent>,
        paragraph: WordParagraphFormat,
    ) -> Self {
        Self {
            font,
            color,
            paragraph,
        }
    }

    pub(crate) fn into_parts(self) -> WordParagraphStylePropertiesParts {
        (self.font, self.color, self.paragraph)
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
    family: Option<WordFontFamilyPlan>,
    size: Option<WordFontSize>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<WordUnderlineStyle>,
    baseline: Option<WordBaselinePosition>,
    strikethrough: Option<bool>,
    emphasis_mark: Option<WordEmphasisMark>,
    scale: Option<WordFontScalePercent>,
    spacing: Option<WordCharSpacing>,
    position: Option<WordBaselineOffset>,
    double_strikethrough: Option<bool>,
    all_caps: Option<bool>,
    small_caps: Option<bool>,
    outline: Option<bool>,
    shadow: Option<bool>,
    emboss: Option<bool>,
    imprint: Option<bool>,
    hidden: Option<bool>,
    kerning: Option<WordKerning>,
    underline_color: Option<WordUnderlineColor>,
    highlight: Option<WordHighlightColor>,
    fit_text: Option<WordFitText>,
}
pub(crate) type WordStyleFontParts = (
    Option<WordFontFamilyPlan>,
    Option<WordFontSize>,
    Option<bool>,
    Option<bool>,
    Option<WordUnderlineStyle>,
    Option<WordBaselinePosition>,
    Option<bool>,
    Option<WordEmphasisMark>,
    Option<WordFontScalePercent>,
    Option<WordCharSpacing>,
    Option<WordBaselineOffset>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<WordKerning>,
    Option<WordUnderlineColor>,
    Option<WordHighlightColor>,
    Option<WordFitText>,
);

impl WordStyleFont {
    pub(crate) fn new(parts: WordStyleFontParts) -> Self {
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
            fit_text,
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
            fit_text,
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
            self.fit_text,
        )
    }

    fn overlay(&mut self, overlay: Self) {
        if overlay.family.is_some() {
            self.family = overlay.family;
        }
        if overlay.size.is_some() {
            self.size = overlay.size;
        }
        if overlay.bold.is_some() {
            self.bold = overlay.bold;
        }
        if overlay.italic.is_some() {
            self.italic = overlay.italic;
        }
        if overlay.underline.is_some() {
            self.underline = overlay.underline;
        }
        if overlay.baseline.is_some() {
            self.baseline = overlay.baseline;
        }
        if overlay.strikethrough.is_some() {
            self.strikethrough = overlay.strikethrough;
        }
        if overlay.emphasis_mark.is_some() {
            self.emphasis_mark = overlay.emphasis_mark;
        }
        if overlay.scale.is_some() {
            self.scale = overlay.scale;
        }
        if overlay.spacing.is_some() {
            self.spacing = overlay.spacing;
        }
        if overlay.position.is_some() {
            self.position = overlay.position;
        }
        if overlay.double_strikethrough.is_some() {
            self.double_strikethrough = overlay.double_strikethrough;
        }
        if overlay.all_caps.is_some() {
            self.all_caps = overlay.all_caps;
        }
        if overlay.small_caps.is_some() {
            self.small_caps = overlay.small_caps;
        }
        if overlay.outline.is_some() {
            self.outline = overlay.outline;
        }
        if overlay.shadow.is_some() {
            self.shadow = overlay.shadow;
        }
        if overlay.emboss.is_some() {
            self.emboss = overlay.emboss;
        }
        if overlay.imprint.is_some() {
            self.imprint = overlay.imprint;
        }
        if overlay.hidden.is_some() {
            self.hidden = overlay.hidden;
        }
        if overlay.kerning.is_some() {
            self.kerning = overlay.kerning;
        }
        if overlay.underline_color.is_some() {
            self.underline_color = overlay.underline_color;
        }
        if overlay.highlight.is_some() {
            self.highlight = overlay.highlight;
        }
        if overlay.fit_text.is_some() {
            self.fit_text = overlay.fit_text;
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum WordFontFamilyIntent {
    Literal(PropertyText),
    ThemeMajor,
    ThemeMinor,
}

/// A per-script font-family plan carrying at least one slot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordFontFamilyPlan {
    ascii: Option<WordFontFamilyIntent>,
    high_ansi: Option<WordFontFamilyIntent>,
    east_asia: Option<WordFontFamilyIntent>,
    complex_script: Option<WordFontFamilyIntent>,
}

pub(crate) type WordFontFamilyPlanParts = (
    Option<WordFontFamilyIntent>,
    Option<WordFontFamilyIntent>,
    Option<WordFontFamilyIntent>,
    Option<WordFontFamilyIntent>,
);

impl WordFontFamilyPlan {
    pub(crate) fn new(parts: WordFontFamilyPlanParts) -> Self {
        let (ascii, high_ansi, east_asia, complex_script) = parts;
        Self {
            ascii,
            high_ansi,
            east_asia,
            complex_script,
        }
    }

    pub(crate) fn into_parts(self) -> WordFontFamilyPlanParts {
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
pub(crate) struct WordFontScalePercent(u16);

impl WordFontScalePercent {
    pub(crate) const fn from_validated(percent: u16) -> Self {
        Self(percent)
    }

    pub(crate) const fn percent(self) -> u16 {
        self.0
    }
}

/// A validated signed character spacing in twips from -31680 through 31680.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordCharSpacing(i16);

impl WordCharSpacing {
    pub(crate) const fn from_validated(twips: i16) -> Self {
        Self(twips)
    }

    pub(crate) const fn twips(self) -> i16 {
        self.0
    }
}

/// A validated signed baseline offset in half-points.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordBaselineOffset(i16);

impl WordBaselineOffset {
    pub(crate) const fn from_validated(half_points: i16) -> Self {
        Self(half_points)
    }

    pub(crate) const fn half_points(self) -> i16 {
        self.0
    }
}

/// A validated kerning threshold in half-points from 0 through 3277.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordKerning(u16);

impl WordKerning {
    pub(crate) const fn from_validated(half_points: u16) -> Self {
        Self(half_points)
    }

    pub(crate) const fn half_points(self) -> u16 {
        self.0
    }
}

/// The color of an explicit underline, merged onto the `w:u` element.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordUnderlineColor {
    Auto,
    Rgb(WordColor),
}

/// A validated `ST_HighlightColor` value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordHighlightColor {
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

/// A validated fit-text target width in twips with an optional run-group ID.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordFitText {
    twips: u32,
    id: Option<u32>,
}

impl WordFitText {
    pub(crate) const fn from_validated(twips: u32, id: Option<u32>) -> Self {
        Self { twips, id }
    }

    pub(crate) const fn twips(self) -> u32 {
        self.twips
    }

    pub(crate) const fn id(self) -> Option<u32> {
        self.id
    }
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
    Distributed,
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
