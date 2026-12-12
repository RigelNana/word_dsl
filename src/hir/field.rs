use super::{HirBookmarkId, ParagraphStyleId};
use crate::source::SourceSpan;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StyleRefTarget {
    Normal,
    Heading(u8),
    Custom(ParagraphStyleId),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ReferenceMode {
    #[default]
    Text,
    Number,
    NumberNoContext,
    NumberFull,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SeqNumberFormat {
    Arabic,
    UpperRoman,
    LowerRoman,
    UpperLetter,
    LowerLetter,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum InlineFieldKind {
    PageNumber,
    PageCount,
    Reference {
        target: HirBookmarkId,
        mode: ReferenceMode,
        suppress_non_delimiters: bool,
        hyperlink: bool,
        cached_result: Option<String>,
    },
    PageReference(HirBookmarkId),
    StyleReference {
        target: StyleRefTarget,
        include_number: bool,
    },
    StyleReferenceChapter {
        level: u8,
        cached_result: Option<String>,
    },
    Seq {
        identifier: String,
        format: SeqNumberFormat,
        reset_at_heading: Option<u8>,
        restart: Option<u32>,
        cached_result: Option<String>,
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

    pub(crate) fn into_parts(self) -> (InlineFieldKind, SourceSpan) {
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum TocTarget {
    Outline(TocLevelRange),
    Sequence(String),
}

pub(crate) struct TableOfContentsIntent {
    target: TocTarget,
    include_page_numbers: bool,
    hyperlinks: bool,
    origin: SourceSpan,
}

impl TableOfContentsIntent {
    pub(crate) const fn new(
        target: TocTarget,
        include_page_numbers: bool,
        hyperlinks: bool,
        origin: SourceSpan,
    ) -> Self {
        Self {
            target,
            include_page_numbers,
            hyperlinks,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (TocTarget, bool, bool, SourceSpan) {
        (
            self.target,
            self.include_page_numbers,
            self.hyperlinks,
            self.origin,
        )
    }
}
