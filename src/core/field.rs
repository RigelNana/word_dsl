use super::{BookmarkName, ParagraphStyleId};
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

impl ReferenceMode {
    pub(crate) fn from_variant(name: &str) -> Option<Self> {
        match name {
            "text" => Some(Self::Text),
            "number" => Some(Self::Number),
            "number_no_context" => Some(Self::NumberNoContext),
            "number_full" => Some(Self::NumberFull),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum SeqNumberFormat {
    #[default]
    Arabic,
    UpperRoman,
    LowerRoman,
    UpperLetter,
    LowerLetter,
}

impl SeqNumberFormat {
    pub(crate) fn from_variant(name: &str) -> Option<Self> {
        match name {
            "arabic" | "decimal" => Some(Self::Arabic),
            "upper_roman" | "roman_upper" => Some(Self::UpperRoman),
            "lower_roman" | "roman_lower" => Some(Self::LowerRoman),
            "upper_letter" | "alphabetic_upper" => Some(Self::UpperLetter),
            "lower_letter" | "alphabetic_lower" => Some(Self::LowerLetter),
            _ => None,
        }
    }

    pub(crate) fn format_value(self, value: u32) -> String {
        match self {
            Self::Arabic => value.to_string(),
            Self::UpperRoman => Self::to_roman(value, true),
            Self::LowerRoman => Self::to_roman(value, false),
            Self::UpperLetter => Self::to_alpha(value, true),
            Self::LowerLetter => Self::to_alpha(value, false),
        }
    }

    fn to_roman(mut value: u32, upper: bool) -> String {
        if value == 0 || value > 3999 {
            return value.to_string();
        }
        const TABLE: &[(u32, &str)] = &[
            (1000, "M"),
            (900, "CM"),
            (500, "D"),
            (400, "CD"),
            (100, "C"),
            (90, "XC"),
            (50, "L"),
            (40, "XL"),
            (10, "X"),
            (9, "IX"),
            (5, "V"),
            (4, "IV"),
            (1, "I"),
        ];
        let mut out = String::new();
        for &(num, sym) in TABLE {
            while value >= num {
                out.push_str(sym);
                value -= num;
            }
        }
        if upper { out } else { out.to_ascii_lowercase() }
    }

    fn to_alpha(mut value: u32, upper: bool) -> String {
        if value == 0 {
            return "0".to_owned();
        }
        let mut chars = Vec::new();
        let base = if upper { b'A' } else { b'a' };
        while value > 0 {
            let rem = ((value - 1) % 26) as u8;
            chars.push((base + rem) as char);
            value = (value - 1) / 26;
        }
        chars.into_iter().rev().collect()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum InlineFieldKind {
    PageNumber,
    PageCount,
    Reference {
        target: BookmarkName,
        mode: ReferenceMode,
        suppress_non_delimiters: bool,
        hyperlink: bool,
        cached_result: Option<String>,
    },
    PageReference(BookmarkName),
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

    pub(crate) fn kind_mut(&mut self) -> &mut InlineFieldKind {
        &mut self.kind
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
    pub(crate) const fn new(start: u8, end: u8) -> Option<Self> {
        if start >= 1 && start <= end && end <= 9 {
            Some(Self { start, end })
        } else {
            None
        }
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
