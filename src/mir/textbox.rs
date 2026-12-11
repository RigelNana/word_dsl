use crate::source::SourceSpan;

use super::{Emu, EmuSize, StoryId, WordColor};

/// Word-compatible default textbox body insets: 0.1 inch left/right, 0.05 inch top/bottom.
const DEFAULT_LEFT_INSET: Emu = Emu::from_rounded(91_440);
const DEFAULT_RIGHT_INSET: Emu = Emu::from_rounded(91_440);
const DEFAULT_TOP_INSET: Emu = Emu::from_rounded(45_720);
const DEFAULT_BOTTOM_INSET: Emu = Emu::from_rounded(45_720);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordHorizontalRelativeTo {
    Page,
    Margin,
    Column,
    Character,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordVerticalRelativeTo {
    Page,
    Margin,
    Paragraph,
    Line,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTextboxWrap {
    None,
    Square,
    Tight,
    Through,
    TopAndBottom,
    BehindText,
    InFrontOfText,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordTextboxMargins {
    top: Emu,
    right: Emu,
    bottom: Emu,
    left: Emu,
}

impl WordTextboxMargins {
    pub(crate) const fn new(top: Emu, right: Emu, bottom: Emu, left: Emu) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub(crate) const fn word_default() -> Self {
        Self {
            top: DEFAULT_TOP_INSET,
            right: DEFAULT_RIGHT_INSET,
            bottom: DEFAULT_BOTTOM_INSET,
            left: DEFAULT_LEFT_INSET,
        }
    }

    pub(crate) const fn into_parts(self) -> (Emu, Emu, Emu, Emu) {
        (self.top, self.right, self.bottom, self.left)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTextboxTextDirection {
    Horizontal,
    VerticalRotated,
    Vertical,
    BottomToTop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTextboxVerticalAlignment {
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTextboxFill {
    None,
    Solid(WordColor),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTextboxBorder {
    None,
    Solid { color: WordColor, width: Emu },
}

pub(crate) struct Textbox {
    extent: EmuSize,
    x: Emu,
    y: Emu,
    horizontal_relative_to: WordHorizontalRelativeTo,
    vertical_relative_to: WordVerticalRelativeTo,
    wrap: WordTextboxWrap,
    margins: WordTextboxMargins,
    wrap_margins: WordTextboxMargins,
    text_direction: Option<WordTextboxTextDirection>,
    vertical_alignment: Option<WordTextboxVerticalAlignment>,
    fill: WordTextboxFill,
    border: WordTextboxBorder,
    z_index: u32,
    allow_overlap: bool,
    lock_anchor: bool,
    lock_position: bool,
    lock_size: bool,
    visible: bool,
    name: Option<String>,
    content: StoryId,
    origin: SourceSpan,
}

impl Textbox {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        extent: EmuSize,
        x: Emu,
        y: Emu,
        horizontal_relative_to: WordHorizontalRelativeTo,
        vertical_relative_to: WordVerticalRelativeTo,
        wrap: WordTextboxWrap,
        margins: WordTextboxMargins,
        wrap_margins: WordTextboxMargins,
        text_direction: Option<WordTextboxTextDirection>,
        vertical_alignment: Option<WordTextboxVerticalAlignment>,
        fill: WordTextboxFill,
        border: WordTextboxBorder,
        z_index: u32,
        allow_overlap: bool,
        lock_anchor: bool,
        lock_position: bool,
        lock_size: bool,
        visible: bool,
        name: Option<String>,
        content: StoryId,
        origin: SourceSpan,
    ) -> Self {
        Self {
            extent,
            x,
            y,
            horizontal_relative_to,
            vertical_relative_to,
            wrap,
            margins,
            wrap_margins,
            text_direction,
            vertical_alignment,
            fill,
            border,
            z_index,
            allow_overlap,
            lock_anchor,
            lock_position,
            lock_size,
            visible,
            name,
            content,
            origin,
        }
    }

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
        EmuSize,
        Emu,
        Emu,
        WordHorizontalRelativeTo,
        WordVerticalRelativeTo,
        WordTextboxWrap,
        WordTextboxMargins,
        WordTextboxMargins,
        Option<WordTextboxTextDirection>,
        Option<WordTextboxVerticalAlignment>,
        WordTextboxFill,
        WordTextboxBorder,
        u32,
        bool,
        bool,
        bool,
        bool,
        bool,
        Option<String>,
        StoryId,
        SourceSpan,
    ) {
        (
            self.extent,
            self.x,
            self.y,
            self.horizontal_relative_to,
            self.vertical_relative_to,
            self.wrap,
            self.margins,
            self.wrap_margins,
            self.text_direction,
            self.vertical_alignment,
            self.fill,
            self.border,
            self.z_index,
            self.allow_overlap,
            self.lock_anchor,
            self.lock_position,
            self.lock_size,
            self.visible,
            self.name,
            self.content,
            self.origin,
        )
    }
}
