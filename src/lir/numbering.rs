use super::Twips;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordNumberingFormat {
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

impl WordNumberingFormat {
    pub(crate) const fn as_ooxml_val(self) -> &'static str {
        match self {
            Self::Bullet => "bullet",
            Self::Decimal => "decimal",
            Self::DecimalZero => "decimalZero",
            Self::LowerRoman => "lowerRoman",
            Self::UpperRoman => "upperRoman",
            Self::LowerLetter => "lowerLetter",
            Self::UpperLetter => "upperLetter",
            Self::ChineseCounting => "chineseCounting",
            Self::ChineseCountingThousand => "chineseCountingThousand",
            Self::ChineseLegalSimplified => "chineseLegalSimplified",
            Self::IdeographTraditional => "ideographTraditional",
            Self::IdeographEnclosedCircle => "ideographEnclosedCircle",
            Self::None => "none",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordNumberingAlignment {
    Left,
    Center,
    Right,
}

impl WordNumberingAlignment {
    pub(crate) const fn as_ooxml_val(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordNumberingSuffix {
    Tab,
    Space,
    Nothing,
}

impl WordNumberingSuffix {
    pub(crate) const fn as_ooxml_val(self) -> &'static str {
        match self {
            Self::Tab => "tab",
            Self::Space => "space",
            Self::Nothing => "nothing",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordNumberingRestart {
    Never,
    AfterLevel(u8),
}

impl WordNumberingRestart {
    pub(crate) const fn ooxml_value(self) -> u8 {
        match self {
            Self::Never => 0,
            Self::AfterLevel(level) => level,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordNumberingIndentation {
    left: Twips,
    hanging: Twips,
}

impl WordNumberingIndentation {
    pub(crate) const fn new(left: Twips, hanging: Twips) -> Self {
        Self { left, hanging }
    }

    pub(crate) const fn left(self) -> Twips {
        self.left
    }

    pub(crate) const fn hanging(self) -> Twips {
        self.hanging
    }
}

pub(crate) struct WordNumberingLevelParts {
    pub(crate) level: u8,
    pub(crate) start: u32,
    pub(crate) format: WordNumberingFormat,
    pub(crate) restart: Option<WordNumberingRestart>,
    pub(crate) paragraph_style: Option<u8>,
    pub(crate) suffix: Option<WordNumberingSuffix>,
    pub(crate) text: String,
    pub(crate) alignment: WordNumberingAlignment,
    pub(crate) indentation: Option<WordNumberingIndentation>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordNumberingLevel {
    level: u8,
    start: u32,
    format: WordNumberingFormat,
    restart: Option<WordNumberingRestart>,
    paragraph_style: Option<u8>,
    suffix: Option<WordNumberingSuffix>,
    text: String,
    alignment: WordNumberingAlignment,
    indentation: Option<WordNumberingIndentation>,
}

impl WordNumberingLevel {
    pub(crate) fn new(parts: WordNumberingLevelParts) -> Self {
        Self {
            level: parts.level,
            start: parts.start,
            format: parts.format,
            restart: parts.restart,
            paragraph_style: parts.paragraph_style,
            suffix: parts.suffix,
            text: parts.text,
            alignment: parts.alignment,
            indentation: parts.indentation,
        }
    }

    pub(crate) const fn level(&self) -> u8 {
        self.level
    }

    pub(crate) const fn start(&self) -> u32 {
        self.start
    }

    pub(crate) const fn format(&self) -> WordNumberingFormat {
        self.format
    }

    pub(crate) const fn restart(&self) -> Option<WordNumberingRestart> {
        self.restart
    }

    pub(crate) const fn paragraph_style(&self) -> Option<u8> {
        self.paragraph_style
    }

    pub(crate) const fn suffix(&self) -> Option<WordNumberingSuffix> {
        self.suffix
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) const fn alignment(&self) -> WordNumberingAlignment {
        self.alignment
    }

    pub(crate) const fn indentation(&self) -> Option<WordNumberingIndentation> {
        self.indentation
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct AbstractNumberId(u32);

impl AbstractNumberId {
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NumberId(u32);

impl NumberId {
    pub(crate) const fn from_instance_index(index: u32) -> Self {
        Self(index + 1)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HeadingNumberingBinding {
    number_id: NumberId,
    level_count: u8,
}

impl HeadingNumberingBinding {
    pub(crate) const fn new(number_id: NumberId, level_count: u8) -> Self {
        Self {
            number_id,
            level_count,
        }
    }

    pub(crate) const fn number_id(self) -> NumberId {
        self.number_id
    }

    pub(crate) const fn level_count(self) -> u8 {
        self.level_count
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NumberingLevel(u8);

impl NumberingLevel {
    pub(crate) const fn from_validated(value: u8) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NumberingReference {
    number_id: NumberId,
    level: NumberingLevel,
}

impl NumberingReference {
    pub(crate) const fn new(number_id: NumberId, level: NumberingLevel) -> Self {
        Self { number_id, level }
    }

    pub(crate) const fn number_id(self) -> NumberId {
        self.number_id
    }

    pub(crate) const fn level(self) -> NumberingLevel {
        self.level
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AbstractNumbering {
    id: AbstractNumberId,
    multilevel: bool,
    levels: Vec<WordNumberingLevel>,
}

impl AbstractNumbering {
    pub(crate) const fn new(
        id: AbstractNumberId,
        multilevel: bool,
        levels: Vec<WordNumberingLevel>,
    ) -> Self {
        Self {
            id,
            multilevel,
            levels,
        }
    }

    pub(crate) const fn id(&self) -> AbstractNumberId {
        self.id
    }

    pub(crate) const fn is_multilevel(&self) -> bool {
        self.multilevel
    }

    pub(crate) fn levels(&self) -> &[WordNumberingLevel] {
        &self.levels
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NumberingLevelOverride {
    level: u8,
    start: u32,
}

impl NumberingLevelOverride {
    pub(crate) const fn new(level: u8, start: u32) -> Self {
        Self { level, start }
    }

    pub(crate) const fn level(self) -> u8 {
        self.level
    }

    pub(crate) const fn start(self) -> u32 {
        self.start
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NumberingInstance {
    id: NumberId,
    definition: AbstractNumberId,
    level_overrides: Vec<NumberingLevelOverride>,
}

impl NumberingInstance {
    pub(crate) const fn new(
        id: NumberId,
        definition: AbstractNumberId,
        level_overrides: Vec<NumberingLevelOverride>,
    ) -> Self {
        Self {
            id,
            definition,
            level_overrides,
        }
    }

    pub(crate) const fn id(&self) -> NumberId {
        self.id
    }

    pub(crate) const fn definition(&self) -> AbstractNumberId {
        self.definition
    }

    pub(crate) fn level_overrides(&self) -> &[NumberingLevelOverride] {
        &self.level_overrides
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordNumbering {
    definitions: Vec<AbstractNumbering>,
    instances: Vec<NumberingInstance>,
}

impl WordNumbering {
    pub(crate) const fn new(
        definitions: Vec<AbstractNumbering>,
        instances: Vec<NumberingInstance>,
    ) -> Self {
        Self {
            definitions,
            instances,
        }
    }

    pub(crate) fn definitions(&self) -> &[AbstractNumbering] {
        &self.definitions
    }

    pub(crate) fn instances(&self) -> &[NumberingInstance] {
        &self.instances
    }
}
