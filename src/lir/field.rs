use crate::source::SourceSpan;

use super::{Run, WordBookmarkName};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FieldRepresentation {
    Simple,
    Complex,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum WordReferenceMode {
    #[default]
    Text,
    Number,
    NumberNoContext,
    NumberFull,
}

impl WordReferenceMode {
    const fn as_ooxml_switch(self) -> Option<&'static str> {
        match self {
            Self::Text => None,
            Self::Number => Some("\\r"),
            Self::NumberNoContext => Some("\\n"),
            Self::NumberFull => Some("\\w"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordSeqFormat {
    Arabic,
    UpperRoman,
    LowerRoman,
    UpperLetter,
    LowerLetter,
}

impl WordSeqFormat {
    const fn as_ooxml_switch(self) -> &'static str {
        match self {
            Self::Arabic => "ARABIC",
            Self::UpperRoman => "ROMAN",
            Self::LowerRoman => "roman",
            Self::UpperLetter => "ALPHABETIC",
            Self::LowerLetter => "alphabetic",
        }
    }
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
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn reference(
        bookmark: WordBookmarkName,
        mode: WordReferenceMode,
        suppress_non_delimiters: bool,
        hyperlink: bool,
        cached_result: Option<Vec<Run>>,
        dirty: bool,
        locked: bool,
        representation: FieldRepresentation,
        origin: SourceSpan,
    ) -> Self {
        let mut instruction = format!(" REF {}", bookmark.to_ooxml());
        if let Some(switch) = mode.as_ooxml_switch() {
            instruction.push(' ');
            instruction.push_str(switch);
            if suppress_non_delimiters {
                instruction.push_str(" \\t");
            }
        }
        if hyperlink {
            instruction.push_str(" \\h");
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

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn list_of_captions(
        sequence: &str,
        include_page_numbers: bool,
        hyperlinks: bool,
        cached_result: Option<Vec<Run>>,
        dirty: bool,
        locked: bool,
        representation: FieldRepresentation,
        origin: SourceSpan,
    ) -> Self {
        let mut instruction = String::from(" TOC \\c \"");
        for ch in sequence.chars() {
            if ch == '"' || ch == '\\' {
                instruction.push('\\');
            }
            instruction.push(ch);
        }
        instruction.push('"');
        if !include_page_numbers {
            instruction.push_str(" \\n");
        }
        if hyperlinks {
            instruction.push_str(" \\h");
        }
        instruction.push_str(" \\z ");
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
    pub(crate) fn seq(
        identifier: &str,
        format: WordSeqFormat,
        reset_at_heading: Option<u8>,
        restart: Option<u32>,
        cached_result: Option<Vec<Run>>,
        dirty: bool,
        locked: bool,
        representation: FieldRepresentation,
        origin: SourceSpan,
    ) -> Self {
        let mut instruction = String::from(" SEQ ");
        let needs_quotes = identifier.is_empty()
            || identifier
                .chars()
                .any(|ch| ch.is_whitespace() || ch == '"' || ch == '\\');
        if needs_quotes {
            instruction.push('"');
            for ch in identifier.chars() {
                if ch == '"' || ch == '\\' {
                    instruction.push('\\');
                }
                instruction.push(ch);
            }
            instruction.push('"');
        } else {
            instruction.push_str(identifier);
        }
        instruction.push_str(" \\* ");
        instruction.push_str(format.as_ooxml_switch());
        if let Some(level) = reset_at_heading {
            instruction.push_str(&format!(" \\s {level}"));
        }
        if let Some(start) = restart {
            instruction.push_str(&format!(" \\r {start}"));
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

    pub(crate) fn style_reference_chapter(
        level: u8,
        cached_result: Option<Vec<Run>>,
        dirty: bool,
        locked: bool,
        representation: FieldRepresentation,
        origin: SourceSpan,
    ) -> Self {
        Self::new(
            format!(" STYLEREF {level} \\s "),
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
