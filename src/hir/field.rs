use super::{HirBookmarkId, ParagraphStyleId};
use crate::source::SourceSpan;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StyleRefTarget {
    Normal,
    Heading(u8),
    Custom(ParagraphStyleId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InlineFieldKind {
    PageNumber,
    PageCount,
    Reference(HirBookmarkId),
    PageReference(HirBookmarkId),
    StyleReference {
        target: StyleRefTarget,
        include_number: bool,
    },
}

pub(crate) struct InlineFieldIntent {
    kind: InlineFieldKind,
    origin: SourceSpan,
}

impl InlineFieldIntent {
    pub(crate) const fn new(kind: InlineFieldKind, origin: SourceSpan) -> Self {
        Self { kind, origin }
    }

    pub(crate) const fn into_parts(self) -> (InlineFieldKind, SourceSpan) {
        (self.kind, self.origin)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TocLevelRange {
    start: u8,
    end: u8,
}

impl TocLevelRange {
    pub(crate) const fn from_validated(start: u8, end: u8) -> Self {
        Self { start, end }
    }

    pub(crate) const fn into_parts(self) -> (u8, u8) {
        (self.start, self.end)
    }
}

pub(crate) struct TableOfContentsIntent {
    levels: TocLevelRange,
    include_page_numbers: bool,
    hyperlinks: bool,
    origin: SourceSpan,
}

impl TableOfContentsIntent {
    pub(crate) const fn new(
        levels: TocLevelRange,
        include_page_numbers: bool,
        hyperlinks: bool,
        origin: SourceSpan,
    ) -> Self {
        Self {
            levels,
            include_page_numbers,
            hyperlinks,
            origin,
        }
    }

    pub(crate) const fn into_parts(self) -> (TocLevelRange, bool, bool, SourceSpan) {
        (
            self.levels,
            self.include_page_numbers,
            self.hyperlinks,
            self.origin,
        )
    }
}
