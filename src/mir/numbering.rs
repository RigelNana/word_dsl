use super::Twips;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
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
    pub(crate) fn default_text(self, level_index: u8) -> String {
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

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum WordNumberingAlignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum WordNumberingSuffix {
    Tab,
    Space,
    Nothing,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum WordNumberingRestart {
    Never,
    AfterLevel(u8),
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct WordNumberingIndentation {
    left: Twips,
    hanging: Twips,
}

impl WordNumberingIndentation {
    pub(crate) const fn new(left: Twips, hanging: Twips) -> Self {
        Self { left, hanging }
    }

    pub(crate) const fn default_for_level(level: u8) -> Self {
        Self {
            left: Twips::from_rounded((level as u32 + 1) * 720),
            hanging: Twips::from_rounded(360),
        }
    }

    pub(crate) const fn left(self) -> Twips {
        self.left
    }

    pub(crate) const fn into_parts(self) -> (Twips, Twips) {
        (self.left, self.hanging)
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

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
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

    pub(crate) const fn format(&self) -> WordNumberingFormat {
        self.format
    }

    pub(crate) const fn indentation(&self) -> Option<WordNumberingIndentation> {
        self.indentation
    }

    pub(crate) fn into_parts(self) -> WordNumberingLevelParts {
        WordNumberingLevelParts {
            level: self.level,
            start: self.start,
            format: self.format,
            restart: self.restart,
            paragraph_style: self.paragraph_style,
            suffix: self.suffix,
            text: self.text,
            alignment: self.alignment,
            indentation: self.indentation,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NumberingDefinitionId(u32);

impl NumberingDefinitionId {
    pub(crate) const fn index(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NumberingInstanceId(u32);

impl NumberingInstanceId {
    pub(crate) const fn index(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NumberingLevel(u8);

impl NumberingLevel {
    pub(crate) const fn new(value: u8) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NumberingReference {
    instance: NumberingInstanceId,
    level: NumberingLevel,
}

impl NumberingReference {
    pub(crate) const fn new(instance: NumberingInstanceId, level: NumberingLevel) -> Self {
        Self { instance, level }
    }

    pub(crate) const fn instance(self) -> NumberingInstanceId {
        self.instance
    }

    pub(crate) const fn level(self) -> NumberingLevel {
        self.level
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HeadingNumberingBinding {
    instance: NumberingInstanceId,
    level_count: u8,
}

impl HeadingNumberingBinding {
    pub(crate) const fn new(instance: NumberingInstanceId, level_count: u8) -> Self {
        Self {
            instance,
            level_count,
        }
    }

    pub(crate) const fn into_parts(self) -> (NumberingInstanceId, u8) {
        (self.instance, self.level_count)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AbstractNumberingPlan {
    id: NumberingDefinitionId,
    multilevel: bool,
    levels: Vec<WordNumberingLevel>,
}

impl AbstractNumberingPlan {
    pub(crate) fn into_parts(self) -> (NumberingDefinitionId, bool, Vec<WordNumberingLevel>) {
        (self.id, self.multilevel, self.levels)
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

    pub(crate) const fn into_parts(self) -> (u8, u32) {
        (self.level, self.start)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NumberingInstancePlan {
    id: NumberingInstanceId,
    definition: NumberingDefinitionId,
    level_overrides: Vec<NumberingLevelOverride>,
}

impl NumberingInstancePlan {
    pub(crate) fn into_parts(
        self,
    ) -> (
        NumberingInstanceId,
        NumberingDefinitionId,
        Vec<NumberingLevelOverride>,
    ) {
        (self.id, self.definition, self.level_overrides)
    }
}

#[derive(Debug, Default, Eq, PartialEq)]
pub(crate) struct NumberingCatalog {
    definitions: Vec<AbstractNumberingPlan>,
    instances: Vec<NumberingInstancePlan>,
}

impl NumberingCatalog {
    pub(crate) const fn new() -> Self {
        Self {
            definitions: Vec::new(),
            instances: Vec::new(),
        }
    }

    pub(crate) fn register_definition(
        &mut self,
        multilevel: bool,
        levels: Vec<WordNumberingLevel>,
    ) -> NumberingDefinitionId {
        if let Some(existing) = self
            .definitions
            .iter()
            .find(|entry| entry.multilevel == multilevel && entry.levels == levels)
        {
            return existing.id;
        }
        let id = NumberingDefinitionId(self.definitions.len() as u32);
        self.definitions.push(AbstractNumberingPlan {
            id,
            multilevel,
            levels,
        });
        id
    }

    pub(crate) fn register_instance(
        &mut self,
        definition: NumberingDefinitionId,
        level_overrides: Vec<NumberingLevelOverride>,
    ) -> NumberingInstanceId {
        let id = NumberingInstanceId(self.instances.len() as u32);
        self.instances.push(NumberingInstancePlan {
            id,
            definition,
            level_overrides,
        });
        id
    }

    pub(crate) fn level_indent(
        &self,
        definition: NumberingDefinitionId,
        level: u8,
    ) -> Option<Twips> {
        self.definitions
            .get(definition.index() as usize)
            .and_then(|plan| plan.levels.iter().find(|entry| entry.level() == level))
            .and_then(|entry| entry.indentation())
            .map(WordNumberingIndentation::left)
    }

    pub(crate) fn builtin_levels(unordered: bool, multilevel: bool) -> Vec<WordNumberingLevel> {
        let count: u8 = if multilevel { 9 } else { 1 };
        (0..count)
            .map(|level| {
                let format = if unordered {
                    WordNumberingFormat::Bullet
                } else {
                    match level % 3 {
                        0 => WordNumberingFormat::Decimal,
                        1 => WordNumberingFormat::LowerLetter,
                        _ => WordNumberingFormat::LowerRoman,
                    }
                };
                WordNumberingLevel::new(WordNumberingLevelParts {
                    level,
                    start: 1,
                    format,
                    restart: None,
                    paragraph_style: None,
                    suffix: None,
                    text: format.default_text(level),
                    alignment: WordNumberingAlignment::Left,
                    indentation: Some(WordNumberingIndentation::default_for_level(level)),
                })
            })
            .collect()
    }

    pub(crate) fn into_parts(self) -> (Vec<AbstractNumberingPlan>, Vec<NumberingInstancePlan>) {
        (self.definitions, self.instances)
    }
}
