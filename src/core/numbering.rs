use crate::source::SourceSpan;

use super::{Length, ListStart};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct NumberingId(u32);

impl NumberingId {
    pub(crate) fn from_index(index: usize) -> Self {
        Self(u32::try_from(index).expect("numbering definition count fits in u32"))
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum NumberingFormat {
    Bullet,
    Decimal,
    DecimalZero,
    LowerRoman,
    UpperRoman,
    LowerLetter,
    UpperLetter,
    ChineseCounting,
    ChineseCountingThousand,
    ChineseLegalSimplified,
    IdeographTraditional,
    IdeographEnclosedCircle,
    None,
}

impl NumberingFormat {
    pub(crate) fn parse_variant(name: &str) -> Option<Self> {
        match name {
            "bullet" => Some(Self::Bullet),
            "decimal" => Some(Self::Decimal),
            "decimal_zero" => Some(Self::DecimalZero),
            "lower_roman" => Some(Self::LowerRoman),
            "upper_roman" => Some(Self::UpperRoman),
            "lower_letter" => Some(Self::LowerLetter),
            "upper_letter" => Some(Self::UpperLetter),
            "chinese_counting" => Some(Self::ChineseCounting),
            "chinese_counting_thousand" => Some(Self::ChineseCountingThousand),
            "chinese_legal" => Some(Self::ChineseLegalSimplified),
            "ideograph_traditional" => Some(Self::IdeographTraditional),
            "ideograph_enclosed_circle" => Some(Self::IdeographEnclosedCircle),
            "none" => Some(Self::None),
            _ => None,
        }
    }

    pub(crate) const fn is_unordered(self) -> bool {
        matches!(self, Self::Bullet | Self::None)
    }

    pub(crate) fn default_text(self, level_index: usize) -> String {
        match self {
            Self::Bullet => match level_index % 3 {
                0 => "•".to_owned(),
                1 => "◦".to_owned(),
                _ => "▪".to_owned(),
            },
            Self::None => String::new(),
            _ => format!("%{}.", level_index + 1),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) enum NumberingAlignment {
    #[default]
    Left,
    Center,
    Right,
}

impl NumberingAlignment {
    pub(crate) fn parse_variant(name: &str) -> Option<Self> {
        match name {
            "left" => Some(Self::Left),
            "center" => Some(Self::Center),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum NumberingSuffix {
    Tab,
    Space,
    Nothing,
}

impl NumberingSuffix {
    pub(crate) fn parse_variant(name: &str) -> Option<Self> {
        match name {
            "tab" => Some(Self::Tab),
            "space" => Some(Self::Space),
            "nothing" => Some(Self::Nothing),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum NumberingRestart {
    Never,
    AfterLevel(u8),
}

pub(crate) struct NumberingLevelParts {
    pub(crate) format: NumberingFormat,
    pub(crate) text: String,
    pub(crate) start: ListStart,
    pub(crate) alignment: NumberingAlignment,
    pub(crate) suffix: Option<NumberingSuffix>,
    pub(crate) indent: Option<Length>,
    pub(crate) hanging: Option<Length>,
    pub(crate) restart: Option<NumberingRestart>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NumberingLevelSpec {
    format: NumberingFormat,
    text: String,
    start: ListStart,
    alignment: NumberingAlignment,
    suffix: Option<NumberingSuffix>,
    indent: Option<Length>,
    hanging: Option<Length>,
    restart: Option<NumberingRestart>,
}

impl NumberingLevelSpec {
    pub(crate) fn new(parts: NumberingLevelParts) -> Self {
        Self {
            format: parts.format,
            text: parts.text,
            start: parts.start,
            alignment: parts.alignment,
            suffix: parts.suffix,
            indent: parts.indent,
            hanging: parts.hanging,
            restart: parts.restart,
        }
    }

    pub(crate) const fn format(&self) -> NumberingFormat {
        self.format
    }

    pub(crate) fn into_parts(self) -> NumberingLevelParts {
        NumberingLevelParts {
            format: self.format,
            text: self.text,
            start: self.start,
            alignment: self.alignment,
            suffix: self.suffix,
            indent: self.indent,
            hanging: self.hanging,
            restart: self.restart,
        }
    }

    pub(crate) fn is_valid_text(text: &str, max_level: usize) -> bool {
        let bytes = text.as_bytes();
        let mut index = 0;
        while index < bytes.len() {
            if bytes[index] == b'%'
                && let Some(&next) = bytes.get(index + 1)
                && next.is_ascii_digit()
            {
                if bytes.get(index + 2).is_some_and(u8::is_ascii_digit) {
                    return false;
                }
                let referenced = usize::from(next - b'0');
                if referenced == 0 || referenced > max_level {
                    return false;
                }
                index += 2;
                continue;
            }
            index += 1;
        }
        true
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NumberingDefinition {
    name: String,
    apply_to_headings: bool,
    levels: Vec<NumberingLevelSpec>,
    origin: SourceSpan,
}

impl NumberingDefinition {
    pub(crate) const fn new(
        name: String,
        apply_to_headings: bool,
        levels: Vec<NumberingLevelSpec>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            name,
            apply_to_headings,
            levels,
            origin,
        }
    }

    pub(crate) fn levels(&self) -> &[NumberingLevelSpec] {
        &self.levels
    }

    pub(crate) fn into_parts(self) -> (String, bool, Vec<NumberingLevelSpec>, SourceSpan) {
        (self.name, self.apply_to_headings, self.levels, self.origin)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct NumberingCatalog {
    definitions: Vec<NumberingDefinition>,
    heading_numbering: Option<NumberingId>,
}

impl NumberingCatalog {
    pub(crate) const fn new(
        definitions: Vec<NumberingDefinition>,
        heading_numbering: Option<NumberingId>,
    ) -> Self {
        Self {
            definitions,
            heading_numbering,
        }
    }

    pub(crate) fn get(&self, id: NumberingId) -> Option<&NumberingDefinition> {
        self.definitions.get(id.index())
    }

    pub(crate) const fn has_heading_numbering(&self) -> bool {
        self.heading_numbering.is_some()
    }

    pub(crate) fn register_internal(&mut self, definition: NumberingDefinition) -> NumberingId {
        let id = NumberingId::from_index(self.definitions.len());
        self.definitions.push(definition);
        id
    }

    pub(crate) fn into_parts(self) -> (Vec<NumberingDefinition>, Option<NumberingId>) {
        (self.definitions, self.heading_numbering)
    }
}
