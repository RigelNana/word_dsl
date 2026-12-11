use crate::source::SourceSpan;

use super::{Run, WordBookmarkName};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FieldRepresentation {
    Simple,
    Complex,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordField {
    instruction: String,
    cached_result: Option<Vec<Run>>,
    dirty: bool,
    locked: bool,
    representation: FieldRepresentation,
    origin: SourceSpan,
}

impl WordField {
    pub(crate) fn page_number(
        cached_result: Option<Vec<Run>>,
        dirty: bool,
        locked: bool,
        representation: FieldRepresentation,
        origin: SourceSpan,
    ) -> Self {
        Self::new(
            " PAGE ".to_owned(),
            cached_result,
            dirty,
            locked,
            representation,
            origin,
        )
    }

    pub(crate) fn page_count(
        cached_result: Option<Vec<Run>>,
        dirty: bool,
        locked: bool,
        representation: FieldRepresentation,
        origin: SourceSpan,
    ) -> Self {
        Self::new(
            " NUMPAGES ".to_owned(),
            cached_result,
            dirty,
            locked,
            representation,
            origin,
        )
    }
    pub(crate) fn reference(
        bookmark: WordBookmarkName,
        cached_result: Option<Vec<Run>>,
        dirty: bool,
        locked: bool,
        representation: FieldRepresentation,
        origin: SourceSpan,
    ) -> Self {
        Self::new(
            format!(" REF {} \\h ", bookmark.to_ooxml()),
            cached_result,
            dirty,
            locked,
            representation,
            origin,
        )
    }

    pub(crate) fn page_reference(
        bookmark: WordBookmarkName,
        cached_result: Option<Vec<Run>>,
        dirty: bool,
        locked: bool,
        representation: FieldRepresentation,
        origin: SourceSpan,
    ) -> Self {
        Self::new(
            format!(" PAGEREF {} \\h ", bookmark.to_ooxml()),
            cached_result,
            dirty,
            locked,
            representation,
            origin,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn style_reference(
        style_argument: &str,
        quoted: bool,
        include_number: bool,
        cached_result: Option<Vec<Run>>,
        dirty: bool,
        locked: bool,
        representation: FieldRepresentation,
        origin: SourceSpan,
    ) -> Self {
        let mut instruction = String::from(" STYLEREF ");
        if quoted {
            instruction.push('"');
            for ch in style_argument.chars() {
                if ch == '"' || ch == '\\' {
                    instruction.push('\\');
                }
                instruction.push(ch);
            }
            instruction.push('"');
        } else {
            instruction.push_str(style_argument);
        }
        if include_number {
            instruction.push_str(" \\n");
        }
        instruction.push(' ');
        Self::new(
            instruction,
            cached_result,
            dirty,
            locked,
            representation,
            origin,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn table_of_contents(
        level_start: u8,
        level_end: u8,
        include_page_numbers: bool,
        hyperlinks: bool,
        cached_result: Option<Vec<Run>>,
        dirty: bool,
        locked: bool,
        representation: FieldRepresentation,
        origin: SourceSpan,
    ) -> Self {
        let mut instruction = format!(" TOC \\o \"{level_start}-{level_end}\"");
        if !include_page_numbers {
            instruction.push_str(" \\n");
        }
        if hyperlinks {
            instruction.push_str(" \\h");
        }
        instruction.push_str(" \\z \\u ");
        Self::new(
            instruction,
            cached_result,
            dirty,
            locked,
            representation,
            origin,
        )
    }

    fn new(
        instruction: String,
        cached_result: Option<Vec<Run>>,
        dirty: bool,
        locked: bool,
        representation: FieldRepresentation,
        origin: SourceSpan,
    ) -> Self {
        Self {
            instruction,
            cached_result,
            dirty,
            locked,
            representation,
            origin,
        }
    }

    pub(crate) fn instruction(&self) -> &str {
        &self.instruction
    }

    pub(crate) fn cached_result(&self) -> Option<&[Run]> {
        self.cached_result.as_deref()
    }

    pub(crate) const fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub(crate) const fn is_locked(&self) -> bool {
        self.locked
    }

    pub(crate) const fn representation(&self) -> FieldRepresentation {
        self.representation
    }

    #[allow(dead_code)]
    pub(crate) const fn origin(&self) -> SourceSpan {
        self.origin
    }
}
