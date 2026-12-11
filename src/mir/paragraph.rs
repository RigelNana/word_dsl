use super::{Twips, WordColor, WordOutlineLevel, WordParagraphAlignment};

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

pub(crate) type WordParagraphFormatParts = (
    Option<WordParagraphAlignment>,
    Option<WordParagraphDirection>,
    Option<WordTextDirection>,
    Option<WordOutlineLevel>,
    WordParagraphIndentation,
    WordParagraphSpacing,
    WordParagraphPagination,
    WordParagraphTypography,
    WordParagraphBorders,
    Option<WordParagraphShading>,
    Vec<WordTabStop>,
);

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
            indentation: WordParagraphIndentation::new(
                None, None, None, None, None, None, None, None,
            ),
            spacing: WordParagraphSpacing::new(None, None, None, None, None),
            pagination: WordParagraphPagination::new(None, None, None, None),
            typography: WordParagraphTypography::new((
                None, None, None, None, None, None, None, None, None, None, None, None,
            )),
            borders: WordParagraphBorders::new(None, None, None, None, None, None),
            shading: None,
            tabs: Vec::new(),
        }
    }

    pub(crate) const fn heading() -> Self {
        Self {
            alignment: None,
            direction: None,
            text_direction: None,
            outline_level: None,
            indentation: WordParagraphIndentation::new(
                None, None, None, None, None, None, None, None,
            ),
            spacing: WordParagraphSpacing::new(None, None, None, None, None),
            pagination: WordParagraphPagination::new(Some(true), Some(true), None, None),
            typography: WordParagraphTypography::new((
                None, None, None, None, None, None, None, None, None, None, None, None,
            )),
            borders: WordParagraphBorders::new(None, None, None, None, None, None),
            shading: None,
            tabs: Vec::new(),
        }
    }

    pub(crate) fn set_default_start_indent(&mut self, start: Twips) {
        if self.indentation.start.is_none() && self.indentation.start_chars.is_none() {
            self.indentation.start =
                Some(i32::try_from(start.value()).expect("validated twips fit in i32"));
        }
    }

    pub(crate) fn into_parts(self) -> WordParagraphFormatParts {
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

    pub(crate) fn into_parts(self) -> WordParagraphTypographyParts {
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
    Rgb(WordColor),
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

    pub(crate) fn into_parts(
        self,
    ) -> (
        WordBorderStyle,
        Option<WordBorderSize>,
        Option<WordBorderSpace>,
        Option<WordParagraphColor>,
    ) {
        (self.style, self.size, self.space, self.color)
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

    #[allow(clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
        Option<WordParagraphBorder>,
        Option<WordParagraphBorder>,
        Option<WordParagraphBorder>,
        Option<WordParagraphBorder>,
        Option<WordParagraphBorder>,
        Option<WordParagraphBorder>,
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

    pub(crate) fn into_parts(
        self,
    ) -> (
        Option<WordParagraphColor>,
        Option<WordParagraphColor>,
        WordShadingPattern,
    ) {
        (self.fill, self.color, self.pattern)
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
    pub(crate) const fn new(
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

    #[allow(clippy::type_complexity)]
    pub(crate) const fn into_parts(
        self,
    ) -> (
        Option<i32>,
        Option<i32>,
        Option<i32>,
        Option<i32>,
        Option<Twips>,
        Option<i32>,
        Option<Twips>,
        Option<i32>,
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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphSpacing {
    before: Option<Twips>,
    before_lines: Option<u32>,
    after: Option<Twips>,
    after_lines: Option<u32>,
    line: Option<WordLineSpacing>,
}

impl WordParagraphSpacing {
    pub(crate) const fn new(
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

    #[allow(clippy::type_complexity)]
    pub(crate) const fn into_parts(
        self,
    ) -> (
        Option<Twips>,
        Option<u32>,
        Option<Twips>,
        Option<u32>,
        Option<WordLineSpacing>,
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
pub(crate) enum WordLineSpacing {
    Multiple(u32),
    Exact(Twips),
    AtLeast(Twips),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordTabStop {
    position: Twips,
    alignment: WordTabAlignment,
    leader: WordTabLeader,
}

impl WordTabStop {
    pub(crate) const fn new(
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

    pub(crate) const fn into_parts(self) -> (Twips, WordTabAlignment, WordTabLeader) {
        (self.position, self.alignment, self.leader)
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
