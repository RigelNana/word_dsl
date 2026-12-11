use super::{Length, ParagraphAlignment, RgbColor, SignedLength};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphFormat {
    alignment: Option<ParagraphAlignment>,
    direction: Option<ParagraphDirection>,
    text_direction: Option<ParagraphTextDirection>,
    outline_level: Option<ParagraphOutlineLevel>,
    indentation: ParagraphIndentation,
    spacing: ParagraphSpacing,
    pagination: ParagraphPagination,
    typography: ParagraphTypography,
    borders: ParagraphBorders,
    shading: Option<ParagraphShading>,
    tabs: Vec<TabStop>,
}

pub(crate) type ParagraphFormatParts = (
    Option<ParagraphAlignment>,
    Option<ParagraphDirection>,
    Option<ParagraphTextDirection>,
    Option<ParagraphOutlineLevel>,
    ParagraphIndentation,
    ParagraphSpacing,
    ParagraphPagination,
    ParagraphTypography,
    ParagraphBorders,
    Option<ParagraphShading>,
    Vec<TabStop>,
);

impl ParagraphFormat {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        alignment: Option<ParagraphAlignment>,
        direction: Option<ParagraphDirection>,
        text_direction: Option<ParagraphTextDirection>,
        outline_level: Option<ParagraphOutlineLevel>,
        indentation: ParagraphIndentation,
        spacing: ParagraphSpacing,
        pagination: ParagraphPagination,
        typography: ParagraphTypography,
        borders: ParagraphBorders,
        shading: Option<ParagraphShading>,
        tabs: Vec<TabStop>,
    ) -> Self {
        Self {
            alignment,
            direction,
            text_direction,
            outline_level,
            indentation,
            spacing,
            pagination,
            typography,
            borders,
            shading,
            tabs,
        }
    }

    pub(crate) fn into_parts(self) -> ParagraphFormatParts {
        (
            self.alignment,
            self.direction,
            self.text_direction,
            self.outline_level,
            self.indentation,
            self.spacing,
            self.pagination,
            self.typography,
            self.borders,
            self.shading,
            self.tabs,
        )
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.alignment.is_none()
            && self.direction.is_none()
            && self.text_direction.is_none()
            && self.outline_level.is_none()
            && self.indentation.start.is_none()
            && self.indentation.start_chars.is_none()
            && self.indentation.end.is_none()
            && self.indentation.end_chars.is_none()
            && self.indentation.first_line.is_none()
            && self.indentation.first_line_chars.is_none()
            && self.indentation.hanging.is_none()
            && self.indentation.hanging_chars.is_none()
            && self.spacing.before.is_none()
            && self.spacing.before_lines.is_none()
            && self.spacing.after.is_none()
            && self.spacing.after_lines.is_none()
            && self.spacing.line.is_none()
            && self.pagination.is_empty()
            && self.typography.is_empty()
            && self.borders.is_empty()
            && self.shading.is_none()
            && self.tabs.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ParagraphDirection {
    Ltr,
    Rtl,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ParagraphTextDirection {
    Horizontal,
    Vertical,
    BottomToTop,
    HorizontalRotated,
    VerticalRotated,
    VerticalLeftToRightRotated,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ParagraphOutlineLevel {
    Body,
    Level(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LineNumbering {
    Include,
    Suppress,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HyphenationMode {
    Auto,
    None,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TextAlignment {
    Auto,
    Top,
    Center,
    Baseline,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphTypography {
    snap_to_grid: Option<bool>,
    line_numbering: Option<LineNumbering>,
    hyphenation: Option<HyphenationMode>,
    auto_space_latin_asian: Option<bool>,
    auto_space_asian_numbers: Option<bool>,
    kinsoku: Option<bool>,
    overflow_punctuation: Option<bool>,
    top_line_punctuation: Option<bool>,
    word_wrap: Option<bool>,
    adjust_right_indent: Option<bool>,
    contextual_spacing: Option<bool>,
    text_alignment: Option<TextAlignment>,
}

pub(crate) type ParagraphTypographyParts = (
    Option<bool>,
    Option<LineNumbering>,
    Option<HyphenationMode>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<TextAlignment>,
);

impl ParagraphTypography {
    pub(crate) const fn new(parts: ParagraphTypographyParts) -> Self {
        let (
            snap_to_grid,
            line_numbering,
            hyphenation,
            auto_space_latin_asian,
            auto_space_asian_numbers,
            kinsoku,
            overflow_punctuation,
            top_line_punctuation,
            word_wrap,
            adjust_right_indent,
            contextual_spacing,
            text_alignment,
        ) = parts;
        Self {
            snap_to_grid,
            line_numbering,
            hyphenation,
            auto_space_latin_asian,
            auto_space_asian_numbers,
            kinsoku,
            overflow_punctuation,
            top_line_punctuation,
            word_wrap,
            adjust_right_indent,
            contextual_spacing,
            text_alignment,
        }
    }

    pub(crate) fn into_parts(self) -> ParagraphTypographyParts {
        (
            self.snap_to_grid,
            self.line_numbering,
            self.hyphenation,
            self.auto_space_latin_asian,
            self.auto_space_asian_numbers,
            self.kinsoku,
            self.overflow_punctuation,
            self.top_line_punctuation,
            self.word_wrap,
            self.adjust_right_indent,
            self.contextual_spacing,
            self.text_alignment,
        )
    }

    const fn is_empty(self) -> bool {
        self.snap_to_grid.is_none()
            && self.line_numbering.is_none()
            && self.hyphenation.is_none()
            && self.auto_space_latin_asian.is_none()
            && self.auto_space_asian_numbers.is_none()
            && self.kinsoku.is_none()
            && self.overflow_punctuation.is_none()
            && self.top_line_punctuation.is_none()
            && self.word_wrap.is_none()
            && self.adjust_right_indent.is_none()
            && self.contextual_spacing.is_none()
            && self.text_alignment.is_none()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BorderStyle {
    None,
    Single,
    Thick,
    Double,
    Dotted,
    Dashed,
    DotDash,
    DotDotDash,
    Triple,
    ThinThickSmallGap,
    ThickThinSmallGap,
    ThinThickThinSmallGap,
    ThinThickMediumGap,
    ThickThinMediumGap,
    ThinThickThinMediumGap,
    ThinThickLargeGap,
    ThickThinLargeGap,
    ThinThickThinLargeGap,
    Wave,
    DoubleWave,
    DashSmallGap,
    DashDotStroked,
    ThreeDEmboss,
    ThreeDEngrave,
    Outset,
    Inset,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BorderSize(u8);

impl BorderSize {
    pub(crate) const fn new(value: u8) -> Option<Self> {
        if value >= 2 && value <= 96 {
            Some(Self(value))
        } else {
            None
        }
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BorderSpace(u8);

impl BorderSpace {
    pub(crate) const fn new(value: u8) -> Option<Self> {
        if value <= 31 { Some(Self(value)) } else { None }
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ParagraphColor {
    Rgb(RgbColor),
    Auto,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ParagraphBorder {
    style: BorderStyle,
    size: Option<BorderSize>,
    space: Option<BorderSpace>,
    color: Option<ParagraphColor>,
}

impl ParagraphBorder {
    pub(crate) const fn new(
        style: BorderStyle,
        size: Option<BorderSize>,
        space: Option<BorderSpace>,
        color: Option<ParagraphColor>,
    ) -> Self {
        Self {
            style,
            size,
            space,
            color,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        BorderStyle,
        Option<BorderSize>,
        Option<BorderSpace>,
        Option<ParagraphColor>,
    ) {
        (self.style, self.size, self.space, self.color)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphBorders {
    top: Option<ParagraphBorder>,
    left: Option<ParagraphBorder>,
    bottom: Option<ParagraphBorder>,
    right: Option<ParagraphBorder>,
    between: Option<ParagraphBorder>,
    bar: Option<ParagraphBorder>,
}

impl ParagraphBorders {
    pub(crate) const fn new(
        top: Option<ParagraphBorder>,
        left: Option<ParagraphBorder>,
        bottom: Option<ParagraphBorder>,
        right: Option<ParagraphBorder>,
        between: Option<ParagraphBorder>,
        bar: Option<ParagraphBorder>,
    ) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
            between,
            bar,
        }
    }

    #[allow(clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
        Option<ParagraphBorder>,
        Option<ParagraphBorder>,
        Option<ParagraphBorder>,
        Option<ParagraphBorder>,
        Option<ParagraphBorder>,
        Option<ParagraphBorder>,
    ) {
        (
            self.top,
            self.left,
            self.bottom,
            self.right,
            self.between,
            self.bar,
        )
    }

    const fn is_empty(self) -> bool {
        self.top.is_none()
            && self.left.is_none()
            && self.bottom.is_none()
            && self.right.is_none()
            && self.between.is_none()
            && self.bar.is_none()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ShadingPattern {
    Clear,
    Solid,
    Percent5,
    Percent10,
    Percent20,
    Percent25,
    Percent50,
    Percent75,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ParagraphShading {
    fill: Option<ParagraphColor>,
    color: Option<ParagraphColor>,
    pattern: ShadingPattern,
}

impl ParagraphShading {
    pub(crate) const fn new(
        fill: Option<ParagraphColor>,
        color: Option<ParagraphColor>,
        pattern: ShadingPattern,
    ) -> Self {
        Self {
            fill,
            color,
            pattern,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Option<ParagraphColor>,
        Option<ParagraphColor>,
        ShadingPattern,
    ) {
        (self.fill, self.color, self.pattern)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphPagination {
    keep_with_next: Option<bool>,
    keep_together: Option<bool>,
    widow_control: Option<bool>,
    page_break_before: Option<bool>,
}

impl ParagraphPagination {
    pub(crate) const fn new(
        keep_with_next: Option<bool>,
        keep_together: Option<bool>,
        widow_control: Option<bool>,
        page_break_before: Option<bool>,
    ) -> Self {
        Self {
            keep_with_next,
            keep_together,
            widow_control,
            page_break_before,
        }
    }

    pub(crate) const fn into_parts(
        self,
    ) -> (Option<bool>, Option<bool>, Option<bool>, Option<bool>) {
        (
            self.keep_with_next,
            self.keep_together,
            self.widow_control,
            self.page_break_before,
        )
    }

    const fn is_empty(self) -> bool {
        self.keep_with_next.is_none()
            && self.keep_together.is_none()
            && self.widow_control.is_none()
            && self.page_break_before.is_none()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CharacterIndent(u32);

impl CharacterIndent {
    pub(crate) const fn new(value: u32) -> Option<Self> {
        if value <= 2147483647 {
            Some(Self(value))
        } else {
            None
        }
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphIndentation {
    start: Option<SignedLength>,
    start_chars: Option<CharacterIndent>,
    end: Option<SignedLength>,
    end_chars: Option<CharacterIndent>,
    first_line: Option<Length>,
    first_line_chars: Option<CharacterIndent>,
    hanging: Option<Length>,
    hanging_chars: Option<CharacterIndent>,
}

impl ParagraphIndentation {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        start: Option<SignedLength>,
        start_chars: Option<CharacterIndent>,
        end: Option<SignedLength>,
        end_chars: Option<CharacterIndent>,
        first_line: Option<Length>,
        first_line_chars: Option<CharacterIndent>,
        hanging: Option<Length>,
        hanging_chars: Option<CharacterIndent>,
    ) -> Self {
        Self {
            start,
            start_chars,
            end,
            end_chars,
            first_line,
            first_line_chars,
            hanging,
            hanging_chars,
        }
    }

    #[allow(clippy::type_complexity)]
    pub(crate) const fn into_parts(
        self,
    ) -> (
        Option<SignedLength>,
        Option<CharacterIndent>,
        Option<SignedLength>,
        Option<CharacterIndent>,
        Option<Length>,
        Option<CharacterIndent>,
        Option<Length>,
        Option<CharacterIndent>,
    ) {
        (
            self.start,
            self.start_chars,
            self.end,
            self.end_chars,
            self.first_line,
            self.first_line_chars,
            self.hanging,
            self.hanging_chars,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LineUnitSpacing(u32);

impl LineUnitSpacing {
    pub(crate) const fn new(value: u32) -> Option<Self> {
        if value <= 31_680 {
            Some(Self(value))
        } else {
            None
        }
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphSpacing {
    before: Option<Length>,
    before_lines: Option<LineUnitSpacing>,
    after: Option<Length>,
    after_lines: Option<LineUnitSpacing>,
    line: Option<LineSpacing>,
}

impl ParagraphSpacing {
    pub(crate) const fn new(
        before: Option<Length>,
        before_lines: Option<LineUnitSpacing>,
        after: Option<Length>,
        after_lines: Option<LineUnitSpacing>,
        line: Option<LineSpacing>,
    ) -> Self {
        Self {
            before,
            before_lines,
            after,
            after_lines,
            line,
        }
    }

    #[allow(clippy::type_complexity)]
    pub(crate) const fn into_parts(
        self,
    ) -> (
        Option<Length>,
        Option<LineUnitSpacing>,
        Option<Length>,
        Option<LineUnitSpacing>,
        Option<LineSpacing>,
    ) {
        (
            self.before,
            self.before_lines,
            self.after,
            self.after_lines,
            self.line,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LineSpacing {
    Multiple { numerator: u128, denominator: u128 },
    Exact(Length),
    AtLeast(Length),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TabStop {
    position: Length,
    alignment: TabAlignment,
    leader: TabLeader,
}

impl TabStop {
    pub(crate) const fn new(position: Length, alignment: TabAlignment, leader: TabLeader) -> Self {
        Self {
            position,
            alignment,
            leader,
        }
    }

    pub(crate) const fn into_parts(self) -> (Length, TabAlignment, TabLeader) {
        (self.position, self.alignment, self.leader)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum TabAlignment {
    #[default]
    Start,
    Center,
    End,
    Decimal,
    Bar,
    Clear,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum TabLeader {
    #[default]
    None,
    Dot,
    Hyphen,
    Underscore,
    Heavy,
    MiddleDot,
}
