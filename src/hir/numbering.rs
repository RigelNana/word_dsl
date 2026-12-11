use super::{Length, ListStart};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct HirNumberingId(u32);

impl HirNumberingId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct HirListId(u32);

impl HirListId {
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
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
    pub(crate) const fn is_unordered(self) -> bool {
        matches!(self, Self::Bullet | Self::None)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum NumberingAlignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum NumberingSuffix {
    Tab,
    Space,
    Nothing,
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
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NumberingDefinition {
    levels: Vec<NumberingLevelSpec>,
}

impl NumberingDefinition {
    pub(crate) const fn new(levels: Vec<NumberingLevelSpec>) -> Self {
        Self { levels }
    }

    pub(crate) fn levels(&self) -> &[NumberingLevelSpec] {
        &self.levels
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct NumberingCatalog {
    definitions: Vec<NumberingDefinition>,
    heading_numbering: Option<HirNumberingId>,
}

impl NumberingCatalog {
    pub(crate) const fn new(
        definitions: Vec<NumberingDefinition>,
        heading_numbering: Option<HirNumberingId>,
    ) -> Self {
        Self {
            definitions,
            heading_numbering,
        }
    }

    pub(crate) fn get(&self, id: HirNumberingId) -> Option<&NumberingDefinition> {
        self.definitions.get(id.index())
    }

    pub(crate) const fn heading_numbering(&self) -> Option<HirNumberingId> {
        self.heading_numbering
    }
}
