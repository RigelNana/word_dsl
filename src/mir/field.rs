use crate::source::SourceSpan;

use super::{MirBookmarkId, Run, WordParagraphStyleId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordStyleRefTarget {
    Normal,
    Heading(u8),
    Custom(WordParagraphStyleId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FieldInstruction {
    PageNumber,
    PageCount,
    TableOfContents(TocOptions),
    Reference(MirBookmarkId),
    PageReference(MirBookmarkId),
    StyleReference {
        target: WordStyleRefTarget,
        include_number: bool,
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
    pub(crate) const fn reference(bookmark: MirBookmarkId, origin: SourceSpan) -> Self {
        Self::new(
            FieldInstruction::Reference(bookmark),
            FieldRepresentation::Simple,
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
