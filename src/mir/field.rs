use crate::source::SourceSpan;

use super::{MirBookmarkId, Run, WordParagraphStyleId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordStyleRefTarget {
    Normal,
    Heading(u8),
    Custom(WordParagraphStyleId),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum WordReferenceMode {
    #[default]
    Text,
    Number,
    NumberNoContext,
    NumberFull,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordSeqFormat {
    Arabic,
    UpperRoman,
    LowerRoman,
    UpperLetter,
    LowerLetter,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum FieldInstruction {
    PageNumber,
    PageCount,
    TableOfContents(TocOptions),
    ListOfCaptions {
        sequence: String,
        include_page_numbers: bool,
        hyperlinks: bool,
    },
    Reference {
        bookmark: MirBookmarkId,
        mode: WordReferenceMode,
        suppress_non_delimiters: bool,
        hyperlink: bool,
    },
    PageReference(MirBookmarkId),
    StyleReference {
        target: WordStyleRefTarget,
        include_number: bool,
    },
    StyleReferenceChapter {
        level: u8,
    },
    Seq {
        identifier: String,
        format: WordSeqFormat,
        reset_at_heading: Option<u8>,
        restart: Option<u32>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TocOptions {
    level_start: u8,
    level_end: u8,
    include_page_numbers: bool,
    hyperlinks: bool,
}

impl TocOptions {
    pub(crate) const fn from_validated(
        level_start: u8,
        level_end: u8,
        include_page_numbers: bool,
        hyperlinks: bool,
    ) -> Self {
        Self {
            level_start,
            level_end,
            include_page_numbers,
            hyperlinks,
        }
    }

    pub(crate) const fn into_parts(self) -> (u8, u8, bool, bool) {
        (
            self.level_start,
            self.level_end,
            self.include_page_numbers,
            self.hyperlinks,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FieldRepresentation {
    Simple,
    Complex,
}

pub(crate) struct WordFieldPlan {
    instruction: FieldInstruction,
    cached_result: Option<Vec<Run>>,
    dirty: bool,
    locked: bool,
    representation: FieldRepresentation,
    origin: SourceSpan,
}

impl WordFieldPlan {
    pub(crate) const fn page_number(origin: SourceSpan) -> Self {
        Self::new(
            FieldInstruction::PageNumber,
            FieldRepresentation::Simple,
            origin,
        )
    }

    pub(crate) const fn page_count(origin: SourceSpan) -> Self {
        Self::new(
            FieldInstruction::PageCount,
            FieldRepresentation::Simple,
            origin,
        )
    }
    pub(crate) const fn reference(
        bookmark: MirBookmarkId,
        mode: WordReferenceMode,
        suppress_non_delimiters: bool,
        hyperlink: bool,
        origin: SourceSpan,
    ) -> Self {
        Self::new(
            FieldInstruction::Reference {
                bookmark,
                mode,
                suppress_non_delimiters,
                hyperlink,
            },
            FieldRepresentation::Simple,
            origin,
        )
    }

    pub(crate) fn reference_with_cached(
        bookmark: MirBookmarkId,
        mode: WordReferenceMode,
        suppress_non_delimiters: bool,
        hyperlink: bool,
        cached_result: Vec<Run>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            instruction: FieldInstruction::Reference {
                bookmark,
                mode,
                suppress_non_delimiters,
                hyperlink,
            },
            cached_result: Some(cached_result),
            dirty: true,
            locked: false,
            representation: FieldRepresentation::Complex,
            origin,
        }
    }

    pub(crate) fn seq(
        identifier: String,
        format: WordSeqFormat,
        reset_at_heading: Option<u8>,
        restart: Option<u32>,
        cached_result: Option<Vec<Run>>,
        origin: SourceSpan,
    ) -> Self {
        let representation = if cached_result.is_some() {
            FieldRepresentation::Complex
        } else {
            FieldRepresentation::Simple
        };
        Self {
            instruction: FieldInstruction::Seq {
                identifier,
                format,
                reset_at_heading,
                restart,
            },
            cached_result,
            dirty: true,
            locked: false,
            representation,
            origin,
        }
    }

    pub(crate) fn style_reference_chapter(
        level: u8,
        cached_result: Option<Vec<Run>>,
        origin: SourceSpan,
    ) -> Self {
        let representation = if cached_result.is_some() {
            FieldRepresentation::Complex
        } else {
            FieldRepresentation::Simple
        };
        Self {
            instruction: FieldInstruction::StyleReferenceChapter { level },
            cached_result,
            dirty: true,
            locked: false,
            representation,
            origin,
        }
    }

    pub(crate) fn list_of_captions(
        sequence: String,
        include_page_numbers: bool,
        hyperlinks: bool,
        origin: SourceSpan,
    ) -> Self {
        Self::new(
            FieldInstruction::ListOfCaptions {
                sequence,
                include_page_numbers,
                hyperlinks,
            },
            FieldRepresentation::Complex,
            origin,
        )
    }

    pub(crate) const fn page_reference(bookmark: MirBookmarkId, origin: SourceSpan) -> Self {
        Self::new(
            FieldInstruction::PageReference(bookmark),
            FieldRepresentation::Simple,
            origin,
        )
    }

    pub(crate) const fn style_reference(
        target: WordStyleRefTarget,
        include_number: bool,
        origin: SourceSpan,
    ) -> Self {
        Self::new(
            FieldInstruction::StyleReference {
                target,
                include_number,
            },
            FieldRepresentation::Simple,
            origin,
        )
    }

    pub(crate) const fn table_of_contents(options: TocOptions, origin: SourceSpan) -> Self {
        Self::new(
            FieldInstruction::TableOfContents(options),
            FieldRepresentation::Complex,
            origin,
        )
    }

    const fn new(
        instruction: FieldInstruction,
        representation: FieldRepresentation,
        origin: SourceSpan,
    ) -> Self {
        Self {
            instruction,
            cached_result: None,
            dirty: true,
            locked: false,
            representation,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        FieldInstruction,
        Option<Vec<Run>>,
        bool,
        bool,
        FieldRepresentation,
        SourceSpan,
    ) {
        (
            self.instruction,
            self.cached_result,
            self.dirty,
            self.locked,
            self.representation,
            self.origin,
        )
    }
}
