use super::{RgbColor, Twips, WordOutlineLevel, WordParagraphAlignment};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphFormat {
    alignment: Option<WordParagraphAlignment>,
    direction: Option<WordParagraphDirection>,
    text_direction: Option<WordTextDirection>,
    outline_level: Option<WordOutlineLevel>,
    indentation: WordParagraphIndentation,
    spacing: WordParagraphSpacing,
    pagination: WordParagraphPagination,
    typography: WordParagraphTypography,
    borders: WordParagraphBorders,
    shading: Option<WordParagraphShading>,
    tabs: Vec<WordTabStop>,
}

impl WordParagraphFormat {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        alignment: Option<WordParagraphAlignment>,
        direction: Option<WordParagraphDirection>,
        text_direction: Option<WordTextDirection>,
        outline_level: Option<WordOutlineLevel>,
        indentation: WordParagraphIndentation,
        spacing: WordParagraphSpacing,
        pagination: WordParagraphPagination,
        typography: WordParagraphTypography,
        borders: WordParagraphBorders,
        shading: Option<WordParagraphShading>,
        tabs: Vec<WordTabStop>,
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

    pub(crate) const fn empty() -> Self {
        Self {
            alignment: None,
            direction: None,
            text_direction: None,
            outline_level: None,
            indentation: WordParagraphIndentation::from_validated(
                None, None, None, None, None, None, None, None,
            ),
            spacing: WordParagraphSpacing::from_validated(None, None, None, None, None),
            pagination: WordParagraphPagination::from_validated(None, None, None, None),
            typography: WordParagraphTypography::new((
                None, None, None, None, None, None, None, None, None, None, None, None,
            )),
            borders: WordParagraphBorders::new(None, None, None, None, None, None),
            shading: None,
            tabs: Vec::new(),
        }
    }

    pub(crate) const fn alignment(&self) -> Option<WordParagraphAlignment> {
        self.alignment
    }

    pub(crate) const fn direction(&self) -> Option<WordParagraphDirection> {
        self.direction
    }

    pub(crate) const fn text_direction(&self) -> Option<WordTextDirection> {
        self.text_direction
    }

    pub(crate) const fn outline_level(&self) -> Option<WordOutlineLevel> {
        self.outline_level
    }

    pub(crate) const fn indentation(&self) -> WordParagraphIndentation {
        self.indentation
    }

    pub(crate) const fn spacing(&self) -> WordParagraphSpacing {
        self.spacing
    }

    pub(crate) const fn keeps_with_next(&self) -> Option<bool> {
        self.pagination.keep_with_next
    }

    pub(crate) const fn keeps_together(&self) -> Option<bool> {
        self.pagination.keep_together
    }

    pub(crate) const fn widow_control(&self) -> Option<bool> {
        self.pagination.widow_control
    }

    pub(crate) const fn page_break_before(&self) -> Option<bool> {
        self.pagination.page_break_before
    }

    pub(crate) const fn snap_to_grid(&self) -> Option<bool> {
        self.typography.snap_to_grid
    }

    pub(crate) const fn line_numbering(&self) -> Option<WordLineNumbering> {
        self.typography.line_numbering
    }

    pub(crate) const fn hyphenation(&self) -> Option<WordHyphenation> {
        self.typography.hyphenation
    }

    pub(crate) const fn auto_space_latin_asian(&self) -> Option<bool> {
        self.typography.auto_space_latin_asian
    }

    pub(crate) const fn auto_space_asian_numbers(&self) -> Option<bool> {
        self.typography.auto_space_asian_numbers
    }

    pub(crate) const fn kinsoku(&self) -> Option<bool> {
        self.typography.kinsoku
    }

    pub(crate) const fn overflow_punctuation(&self) -> Option<bool> {
        self.typography.overflow_punctuation
    }

    pub(crate) const fn top_line_punctuation(&self) -> Option<bool> {
        self.typography.top_line_punctuation
    }

    pub(crate) const fn word_wrap(&self) -> Option<bool> {
        self.typography.word_wrap
    }

    pub(crate) const fn adjust_right_indent(&self) -> Option<bool> {
        self.typography.adjust_right_indent
    }

    pub(crate) const fn contextual_spacing(&self) -> Option<bool> {
        self.typography.contextual_spacing
    }

    pub(crate) const fn text_alignment(&self) -> Option<WordTextAlignment> {
        self.typography.text_alignment
    }

    pub(crate) const fn borders(&self) -> &WordParagraphBorders {
        &self.borders
    }

    pub(crate) const fn shading(&self) -> Option<WordParagraphShading> {
        self.shading
    }

    pub(crate) fn tabs(&self) -> &[WordTabStop] {
        &self.tabs
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.alignment.is_none()
            && self.direction.is_none()
            && self.text_direction.is_none()
            && self.outline_level.is_none()
            && self.indentation.is_empty()
            && self.spacing.is_empty()
            && self.pagination.is_empty()
            && self.typography.is_empty()
            && self.borders.is_empty()
            && self.shading.is_none()
            && self.tabs.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordParagraphDirection {
    Ltr,
    Rtl,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTextDirection {
    Horizontal,
    Vertical,
    BottomToTop,
    HorizontalRotated,
    VerticalRotated,
    VerticalLeftToRightRotated,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordLineNumbering {
    Include,
    Suppress,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordHyphenation {
    Auto,
    None,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTextAlignment {
    Auto,
    Top,
    Center,
    Baseline,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphTypography {
    snap_to_grid: Option<bool>,
    line_numbering: Option<WordLineNumbering>,
    hyphenation: Option<WordHyphenation>,
    auto_space_latin_asian: Option<bool>,
    auto_space_asian_numbers: Option<bool>,
    kinsoku: Option<bool>,
    overflow_punctuation: Option<bool>,
    top_line_punctuation: Option<bool>,
    word_wrap: Option<bool>,
    adjust_right_indent: Option<bool>,
    contextual_spacing: Option<bool>,
    text_alignment: Option<WordTextAlignment>,
}

pub(crate) type WordParagraphTypographyParts = (
    Option<bool>,
    Option<WordLineNumbering>,
    Option<WordHyphenation>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<bool>,
    Option<WordTextAlignment>,
);

impl WordParagraphTypography {
    pub(crate) const fn new(parts: WordParagraphTypographyParts) -> Self {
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
pub(crate) enum WordBorderStyle {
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
pub(crate) struct WordBorderSize(u8);

impl WordBorderSize {
    pub(crate) const fn from_validated(value: u8) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordBorderSpace(u8);

impl WordBorderSpace {
    pub(crate) const fn from_validated(value: u8) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordParagraphColor {
    Rgb(RgbColor),
    Auto,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordParagraphBorder {
    style: WordBorderStyle,
    size: Option<WordBorderSize>,
    space: Option<WordBorderSpace>,
    color: Option<WordParagraphColor>,
}

impl WordParagraphBorder {
    pub(crate) const fn from_validated(
        style: WordBorderStyle,
        size: Option<WordBorderSize>,
        space: Option<WordBorderSpace>,
        color: Option<WordParagraphColor>,
    ) -> Self {
        Self {
            style,
            size,
            space,
            color,
        }
    }

    pub(crate) const fn style(&self) -> WordBorderStyle {
        self.style
    }

    pub(crate) const fn size(&self) -> Option<WordBorderSize> {
        self.size
    }

    pub(crate) const fn space(&self) -> Option<WordBorderSpace> {
        self.space
    }

    pub(crate) const fn color(&self) -> Option<WordParagraphColor> {
        self.color
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphBorders {
    top: Option<WordParagraphBorder>,
    left: Option<WordParagraphBorder>,
    bottom: Option<WordParagraphBorder>,
    right: Option<WordParagraphBorder>,
    between: Option<WordParagraphBorder>,
    bar: Option<WordParagraphBorder>,
}

impl WordParagraphBorders {
    pub(crate) const fn new(
        top: Option<WordParagraphBorder>,
        left: Option<WordParagraphBorder>,
        bottom: Option<WordParagraphBorder>,
        right: Option<WordParagraphBorder>,
        between: Option<WordParagraphBorder>,
        bar: Option<WordParagraphBorder>,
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

    pub(crate) const fn top(&self) -> Option<WordParagraphBorder> {
        self.top
    }

    pub(crate) const fn left(&self) -> Option<WordParagraphBorder> {
        self.left
    }

    pub(crate) const fn bottom(&self) -> Option<WordParagraphBorder> {
        self.bottom
    }

    pub(crate) const fn right(&self) -> Option<WordParagraphBorder> {
        self.right
    }

    pub(crate) const fn between(&self) -> Option<WordParagraphBorder> {
        self.between
    }

    pub(crate) const fn bar(&self) -> Option<WordParagraphBorder> {
        self.bar
    }

    pub(crate) const fn is_empty(self) -> bool {
        self.top.is_none()
            && self.left.is_none()
            && self.bottom.is_none()
            && self.right.is_none()
            && self.between.is_none()
            && self.bar.is_none()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordShadingPattern {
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
pub(crate) struct WordParagraphShading {
    fill: Option<WordParagraphColor>,
    color: Option<WordParagraphColor>,
    pattern: WordShadingPattern,
}

impl WordParagraphShading {
    pub(crate) const fn new(
        fill: Option<WordParagraphColor>,
        color: Option<WordParagraphColor>,
        pattern: WordShadingPattern,
    ) -> Self {
        Self {
            fill,
            color,
            pattern,
        }
    }

    pub(crate) const fn fill(&self) -> Option<WordParagraphColor> {
        self.fill
    }

    pub(crate) const fn color(&self) -> Option<WordParagraphColor> {
        self.color
    }

    pub(crate) const fn pattern(&self) -> WordShadingPattern {
        self.pattern
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphPagination {
    keep_with_next: Option<bool>,
    keep_together: Option<bool>,
    widow_control: Option<bool>,
    page_break_before: Option<bool>,
}

impl WordParagraphPagination {
    pub(crate) const fn from_validated(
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

    const fn is_empty(self) -> bool {
        self.keep_with_next.is_none()
            && self.keep_together.is_none()
            && self.widow_control.is_none()
            && self.page_break_before.is_none()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphIndentation {
    start: Option<i32>,
    start_chars: Option<i32>,
    end: Option<i32>,
    end_chars: Option<i32>,
    first_line: Option<Twips>,
    first_line_chars: Option<i32>,
    hanging: Option<Twips>,
    hanging_chars: Option<i32>,
}

impl WordParagraphIndentation {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn from_validated(
        start: Option<i32>,
        start_chars: Option<i32>,
        end: Option<i32>,
        end_chars: Option<i32>,
        first_line: Option<Twips>,
        first_line_chars: Option<i32>,
        hanging: Option<Twips>,
        hanging_chars: Option<i32>,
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

    pub(crate) const fn start(self) -> Option<i32> {
        self.start
    }

    pub(crate) const fn start_chars(self) -> Option<i32> {
        self.start_chars
    }

    pub(crate) const fn end(self) -> Option<i32> {
        self.end
    }

    pub(crate) const fn end_chars(self) -> Option<i32> {
        self.end_chars
    }

    pub(crate) const fn first_line(self) -> Option<Twips> {
        self.first_line
    }

    pub(crate) const fn first_line_chars(self) -> Option<i32> {
        self.first_line_chars
    }

    pub(crate) const fn hanging(self) -> Option<Twips> {
        self.hanging
    }

    pub(crate) const fn hanging_chars(self) -> Option<i32> {
        self.hanging_chars
    }

    const fn is_empty(self) -> bool {
        self.start.is_none()
            && self.start_chars.is_none()
            && self.end.is_none()
            && self.end_chars.is_none()
            && self.first_line.is_none()
            && self.first_line_chars.is_none()
            && self.hanging.is_none()
            && self.hanging_chars.is_none()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphSpacing {
    before: Option<Twips>,
    before_lines: Option<u32>,
    after: Option<Twips>,
    after_lines: Option<u32>,
    line: Option<WordLineSpacing>,
}

impl WordParagraphSpacing {
    pub(crate) const fn from_validated(
        before: Option<Twips>,
        before_lines: Option<u32>,
        after: Option<Twips>,
        after_lines: Option<u32>,
        line: Option<WordLineSpacing>,
    ) -> Self {
        Self {
            before,
            before_lines,
            after,
            after_lines,
            line,
        }
    }

    pub(crate) const fn before(self) -> Option<Twips> {
        self.before
    }

    pub(crate) const fn before_lines(self) -> Option<u32> {
        self.before_lines
    }

    pub(crate) const fn after(self) -> Option<Twips> {
        self.after
    }

    pub(crate) const fn after_lines(self) -> Option<u32> {
        self.after_lines
    }

    pub(crate) const fn line(self) -> Option<WordLineSpacing> {
        self.line
    }

    const fn is_empty(self) -> bool {
        self.before.is_none()
            && self.before_lines.is_none()
            && self.after.is_none()
            && self.after_lines.is_none()
            && self.line.is_none()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordLineSpacing {
    Multiple(u32),
    Exact(Twips),
    AtLeast(Twips),
}

impl WordLineSpacing {
    pub(crate) const fn value(self) -> u32 {
        match self {
            Self::Multiple(value) => value,
            Self::Exact(value) | Self::AtLeast(value) => value.value(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordTabStop {
    position: Twips,
    alignment: WordTabAlignment,
    leader: WordTabLeader,
}

impl WordTabStop {
    pub(crate) const fn from_validated(
        position: Twips,
        alignment: WordTabAlignment,
        leader: WordTabLeader,
    ) -> Self {
        Self {
            position,
            alignment,
            leader,
        }
    }

    pub(crate) const fn position(self) -> Twips {
        self.position
    }

    pub(crate) const fn alignment(self) -> WordTabAlignment {
        self.alignment
    }

    pub(crate) const fn leader(self) -> WordTabLeader {
        self.leader
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTabAlignment {
    Start,
    Center,
    End,
    Decimal,
    Bar,
    Clear,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTabLeader {
    None,
    Dot,
    Hyphen,
    Underscore,
    Heavy,
    MiddleDot,
}
