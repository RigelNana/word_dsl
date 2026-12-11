use crate::source::SourceSpan;

use super::{DocumentBlock, Emu, EmuSize, RgbColor};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordHorizontalRelativeTo {
    Page,
    Margin,
    Column,
    Character,
}

impl WordHorizontalRelativeTo {
    pub(crate) const fn as_ooxml(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Margin => "margin",
            Self::Column => "column",
            Self::Character => "character",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordVerticalRelativeTo {
    Page,
    Margin,
    Paragraph,
    Line,
}

impl WordVerticalRelativeTo {
    pub(crate) const fn as_ooxml(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Margin => "margin",
            Self::Paragraph => "paragraph",
            Self::Line => "line",
        }
    }
}

/// The wrap family written as the single `wp:anchor` wrap child.
///
/// `BehindText` and `InFrontOfText` both lower to the `wrapNone` element and are
/// distinguished by `wp:anchor@behindDoc`; the emitter derives that from the model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTextboxWrap {
    None,
    Square,
    Tight,
    Through,
    TopAndBottom,
}

/// Text distance from the wrapped text, stored as `wp:anchor@distT/distB/distL/distR`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordWrapMargins {
    top: Emu,
    right: Emu,
    bottom: Emu,
    left: Emu,
}

impl WordWrapMargins {
    pub(crate) const fn from_validated(top: Emu, right: Emu, bottom: Emu, left: Emu) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub(crate) const fn into_parts(self) -> (Emu, Emu, Emu, Emu) {
        (self.top, self.right, self.bottom, self.left)
    }
}

/// Inner text insets written as `wps:bodyPr@tIns/rIns/bIns/lIns`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordBodyMargins {
    top: Emu,
    right: Emu,
    bottom: Emu,
    left: Emu,
}

impl WordBodyMargins {
    pub(crate) const fn from_validated(top: Emu, right: Emu, bottom: Emu, left: Emu) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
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

impl WordTextboxTextDirection {
    pub(crate) const fn as_ooxml(self) -> &'static str {
        match self {
            Self::Horizontal => "horz",
            Self::VerticalRotated => "eaVert",
            Self::Vertical => "vert",
            Self::BottomToTop => "vert270",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTextboxVerticalAlignment {
    Top,
    Center,
    Bottom,
}

impl WordTextboxVerticalAlignment {
    pub(crate) const fn as_ooxml(self) -> &'static str {
        match self {
            Self::Top => "t",
            Self::Center => "ctr",
            Self::Bottom => "b",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTextboxFill {
    None,
    Solid(RgbColor),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTextboxBorder {
    None,
    Solid { color: RgbColor, width: Emu },
}

/// A floating DrawingML text box anchored in one Word story.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordTextbox {
    document_property_id: u32,
    name: String,
    visible: bool,
    behind_doc: bool,
    locked: bool,
    allow_overlap: bool,
    relative_height: u32,
    horizontal_relative_to: WordHorizontalRelativeTo,
    x: Emu,
    vertical_relative_to: WordVerticalRelativeTo,
    y: Emu,
    extent: EmuSize,
    wrap: WordTextboxWrap,
    wrap_margins: WordWrapMargins,
    body_margins: WordBodyMargins,
    text_direction: Option<WordTextboxTextDirection>,
    vertical_alignment: Option<WordTextboxVerticalAlignment>,
    fill: WordTextboxFill,
    border: WordTextboxBorder,
    lock_position: bool,
    lock_size: bool,
    blocks: Vec<DocumentBlock>,
    origin: SourceSpan,
}

impl WordTextbox {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn from_source(
        document_property_id: u32,
        name: String,
        visible: bool,
        behind_doc: bool,
        locked: bool,
        allow_overlap: bool,
        relative_height: u32,
        horizontal_relative_to: WordHorizontalRelativeTo,
        x: Emu,
        vertical_relative_to: WordVerticalRelativeTo,
        y: Emu,
        extent: EmuSize,
        wrap: WordTextboxWrap,
        wrap_margins: WordWrapMargins,
        body_margins: WordBodyMargins,
        text_direction: Option<WordTextboxTextDirection>,
        vertical_alignment: Option<WordTextboxVerticalAlignment>,
        fill: WordTextboxFill,
        border: WordTextboxBorder,
        lock_position: bool,
        lock_size: bool,
        blocks: Vec<DocumentBlock>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            document_property_id,
            name,
            visible,
            behind_doc,
            locked,
            allow_overlap,
            relative_height,
            horizontal_relative_to,
            x,
            vertical_relative_to,
            y,
            extent,
            wrap,
            wrap_margins,
            body_margins,
            text_direction,
            vertical_alignment,
            fill,
            border,
            lock_position,
            lock_size,
            blocks,
            origin,
        }
    }

    pub(crate) const fn document_property_id(&self) -> u32 {
        self.document_property_id
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) const fn visible(&self) -> bool {
        self.visible
    }

    pub(crate) const fn behind_doc(&self) -> bool {
        self.behind_doc
    }

    pub(crate) const fn locked(&self) -> bool {
        self.locked
    }

    pub(crate) const fn allow_overlap(&self) -> bool {
        self.allow_overlap
    }

    pub(crate) const fn relative_height(&self) -> u32 {
        self.relative_height
    }

    pub(crate) const fn horizontal_relative_to(&self) -> WordHorizontalRelativeTo {
        self.horizontal_relative_to
    }

    pub(crate) const fn x(&self) -> Emu {
        self.x
    }

    pub(crate) const fn vertical_relative_to(&self) -> WordVerticalRelativeTo {
        self.vertical_relative_to
    }

    pub(crate) const fn y(&self) -> Emu {
        self.y
    }

    pub(crate) const fn extent(&self) -> EmuSize {
        self.extent
    }

    pub(crate) const fn wrap(&self) -> WordTextboxWrap {
        self.wrap
    }

    pub(crate) const fn wrap_margins(&self) -> WordWrapMargins {
        self.wrap_margins
    }

    pub(crate) const fn body_margins(&self) -> WordBodyMargins {
        self.body_margins
    }

    pub(crate) const fn text_direction(&self) -> Option<WordTextboxTextDirection> {
        self.text_direction
    }

    pub(crate) const fn vertical_alignment(&self) -> Option<WordTextboxVerticalAlignment> {
        self.vertical_alignment
    }

    pub(crate) const fn fill(&self) -> WordTextboxFill {
        self.fill
    }

    pub(crate) const fn border(&self) -> WordTextboxBorder {
        self.border
    }

    pub(crate) const fn lock_position(&self) -> bool {
        self.lock_position
    }

    pub(crate) const fn lock_size(&self) -> bool {
        self.lock_size
    }

    pub(crate) fn blocks(&self) -> &[DocumentBlock] {
        &self.blocks
    }

    /// Returns the originating DSL range.
    pub const fn origin(&self) -> SourceSpan {
        self.origin
    }
}
