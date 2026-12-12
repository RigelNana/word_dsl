use super::{HeadingNumberingBinding, Text, WordParagraphFormat};

/// Document-level default language tags emitted in `w:docDefaults`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordDefaultLanguages {
    latin: Option<Text>,
    east_asia: Option<Text>,
}

impl WordDefaultLanguages {
    pub(crate) const fn new(latin: Option<Text>, east_asia: Option<Text>) -> Self {
        Self { latin, east_asia }
    }

    pub(crate) const fn latin(&self) -> Option<&Text> {
        self.latin.as_ref()
    }

    pub(crate) const fn east_asia(&self) -> Option<&Text> {
        self.east_asia.as_ref()
    }
}

/// The paragraph and character styles required by a compiled document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordStyles {
    default_languages: Option<WordDefaultLanguages>,
    includes_headings: bool,
    heading_numbering: Option<HeadingNumberingBinding>,
    normal_style: Option<Box<WordParagraphStyleProperties>>,
    heading_styles: Box<[Option<WordParagraphStyleProperties>; 9]>,
    toc_styles: Box<[Option<WordParagraphStyleProperties>; 9]>,
    paragraph_styles: Vec<WordParagraphStyle>,
    character_styles: Vec<WordCharacterStyle>,
}

impl WordStyles {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        default_languages: Option<WordDefaultLanguages>,
        includes_headings: bool,
        heading_numbering: Option<HeadingNumberingBinding>,
        normal_style: Option<WordParagraphStyleProperties>,
        heading_styles: [Option<WordParagraphStyleProperties>; 9],
        toc_styles: [Option<WordParagraphStyleProperties>; 9],
        paragraph_styles: Vec<WordParagraphStyle>,
        character_styles: Vec<WordCharacterStyle>,
    ) -> Self {
        Self {
            default_languages,
            includes_headings,
            heading_numbering,
            normal_style: normal_style.map(Box::new),
            heading_styles: Box::new(heading_styles),
            toc_styles: Box::new(toc_styles),
            paragraph_styles,
            character_styles,
        }
    }

    pub(crate) const fn default_languages(&self) -> Option<&WordDefaultLanguages> {
        self.default_languages.as_ref()
    }

    pub(crate) const fn includes_headings(&self) -> bool {
        self.includes_headings
    }

    pub(crate) const fn heading_numbering(&self) -> Option<HeadingNumberingBinding> {
        self.heading_numbering
    }

    pub(crate) fn normal_style(&self) -> Option<&WordParagraphStyleProperties> {
        self.normal_style.as_deref()
    }

    pub(crate) fn heading_style(&self, index: usize) -> Option<&WordParagraphStyleProperties> {
        self.heading_styles.get(index).and_then(Option::as_ref)
    }

    pub(crate) fn toc_style(&self, index: usize) -> Option<&WordParagraphStyleProperties> {
        self.toc_styles.get(index).and_then(Option::as_ref)
    }

    pub(crate) fn paragraph_styles(&self) -> &[WordParagraphStyle] {
        &self.paragraph_styles
    }

    pub(crate) fn character_styles(&self) -> &[WordCharacterStyle] {
        &self.character_styles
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
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordCharacterStyle {
    id: WordCharacterStyleId,
    name: String,
    properties: WordCharacterStyleProperties,
}

impl WordCharacterStyle {
    pub(crate) const fn new(
        id: WordCharacterStyleId,
        name: String,
        properties: WordCharacterStyleProperties,
    ) -> Self {
        Self {
            id,
            name,
            properties,
        }
    }

    pub(crate) const fn id(&self) -> WordCharacterStyleId {
        self.id
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) const fn properties(&self) -> &WordCharacterStyleProperties {
        &self.properties
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordCharacterStyleProperties {
    font: WordStyleFont,
    color: Option<WordColorIntent>,
}

impl WordCharacterStyleProperties {
    pub(crate) const fn new(font: WordStyleFont, color: Option<WordColorIntent>) -> Self {
        Self { font, color }
    }

    pub(crate) const fn font(&self) -> &WordStyleFont {
        &self.font
    }

    pub(crate) const fn color(&self) -> Option<WordColorIntent> {
        self.color
    }

    pub(crate) const fn empty() -> Self {
        Self {
            font: WordStyleFont::empty(),
            color: None,
        }
    }

    pub(crate) const fn set_bold(&mut self) {
        self.font.bold = Some(true);
    }

    pub(crate) const fn set_italic(&mut self) {
        self.font.italic = Some(true);
    }

    pub(crate) const fn set_underline(&mut self) {
        self.font.underline = Some(WordUnderlineStyle::Single);
    }

    pub(crate) const fn set_superscript(&mut self) {
        self.font.baseline = Some(WordBaselinePosition::Superscript);
    }

    pub(crate) const fn set_subscript(&mut self) {
        self.font.baseline = Some(WordBaselinePosition::Subscript);
    }

    pub(crate) const fn set_strikethrough(&mut self) {
        self.font.strikethrough = Some(true);
    }

    pub(crate) const fn is_bold(&self) -> bool {
        matches!(self.font.bold, Some(true))
    }

    pub(crate) const fn is_italic(&self) -> bool {
        matches!(self.font.italic, Some(true))
    }

    pub(crate) const fn is_underlined(&self) -> bool {
        matches!(self.font.underline, Some(WordUnderlineStyle::Single))
    }

    pub(crate) const fn is_superscript(&self) -> bool {
        matches!(self.font.baseline, Some(WordBaselinePosition::Superscript))
    }

    pub(crate) const fn is_subscript(&self) -> bool {
        matches!(self.font.baseline, Some(WordBaselinePosition::Subscript))
    }

    pub(crate) const fn is_strikethrough(&self) -> bool {
        matches!(self.font.strikethrough, Some(true))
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
    paragraph: WordParagraphFormat,
}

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

    pub(crate) const fn font(&self) -> &WordStyleFont {
        &self.font
    }

    pub(crate) const fn color(&self) -> Option<WordColorIntent> {
        self.color
    }

    pub(crate) const fn paragraph(&self) -> &WordParagraphFormat {
        &self.paragraph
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

    const fn empty() -> Self {
        Self {
            family: None,
            size: None,
            bold: None,
            italic: None,
            underline: None,
            baseline: None,
            strikethrough: None,
            emphasis_mark: None,
            scale: None,
            spacing: None,
            position: None,
            double_strikethrough: None,
            all_caps: None,
            small_caps: None,
            outline: None,
            shadow: None,
            emboss: None,
            imprint: None,
            hidden: None,
            kerning: None,
            underline_color: None,
            highlight: None,
            fit_text: None,
        }
    }

    pub(crate) const fn family(&self) -> Option<&WordFontFamilyPlan> {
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

    pub(crate) const fn scale(&self) -> Option<WordFontScalePercent> {
        self.scale
    }

    pub(crate) const fn spacing(&self) -> Option<WordCharSpacing> {
        self.spacing
    }

    pub(crate) const fn position(&self) -> Option<WordBaselineOffset> {
        self.position
    }

    pub(crate) const fn double_strikethrough(&self) -> Option<bool> {
        self.double_strikethrough
    }

    pub(crate) const fn all_caps(&self) -> Option<bool> {
        self.all_caps
    }

    pub(crate) const fn small_caps(&self) -> Option<bool> {
        self.small_caps
    }

    pub(crate) const fn outline(&self) -> Option<bool> {
        self.outline
    }

    pub(crate) const fn shadow(&self) -> Option<bool> {
        self.shadow
    }

    pub(crate) const fn emboss(&self) -> Option<bool> {
        self.emboss
    }

    pub(crate) const fn imprint(&self) -> Option<bool> {
        self.imprint
    }

    pub(crate) const fn hidden(&self) -> Option<bool> {
        self.hidden
    }

    pub(crate) const fn kerning(&self) -> Option<WordKerning> {
        self.kerning
    }

    pub(crate) const fn underline_color(&self) -> Option<WordUnderlineColor> {
        self.underline_color
    }

    pub(crate) const fn highlight(&self) -> Option<WordHighlightColor> {
        self.highlight
    }

    pub(crate) const fn fit_text(&self) -> Option<WordFitText> {
        self.fit_text
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum WordFontFamilyIntent {
    Literal(Text),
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

    pub(crate) const fn ascii(&self) -> Option<&WordFontFamilyIntent> {
        self.ascii.as_ref()
    }

    pub(crate) const fn high_ansi(&self) -> Option<&WordFontFamilyIntent> {
        self.high_ansi.as_ref()
    }

    pub(crate) const fn east_asia(&self) -> Option<&WordFontFamilyIntent> {
        self.east_asia.as_ref()
    }

    pub(crate) const fn complex_script(&self) -> Option<&WordFontFamilyIntent> {
        self.complex_script.as_ref()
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
    Rgb(RgbColor),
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
    Rgb(RgbColor),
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
