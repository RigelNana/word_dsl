#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NumberingKind {
    Bullet,
    Decimal,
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
    const ZERO: Self = Self(0);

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
    pub(crate) const fn instance(self) -> NumberingInstanceId {
        self.instance
    }

    pub(crate) const fn level(self) -> NumberingLevel {
        self.level
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct AbstractNumberingPlan {
    id: NumberingDefinitionId,
    kind: NumberingKind,
}

impl AbstractNumberingPlan {
    pub(crate) const fn into_parts(self) -> (NumberingDefinitionId, NumberingKind) {
        (self.id, self.kind)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NumberingInstancePlan {
    id: NumberingInstanceId,
    definition: NumberingDefinitionId,
    start_override: Option<u32>,
}

impl NumberingInstancePlan {
    pub(crate) const fn into_parts(
        self,
    ) -> (NumberingInstanceId, NumberingDefinitionId, Option<u32>) {
        (self.id, self.definition, self.start_override)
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

    pub(crate) fn register_list(&mut self, kind: NumberingKind, start: u32) -> NumberingReference {
        let definition =
            if let Some(definition) = self.definitions.iter().find(|entry| entry.kind == kind) {
                definition.id
            } else {
                let id = NumberingDefinitionId(self.definitions.len() as u32);
                self.definitions.push(AbstractNumberingPlan { id, kind });
                id
            };
        let instance = NumberingInstanceId(self.instances.len() as u32);
        self.instances.push(NumberingInstancePlan {
            id: instance,
            definition,
            start_override: (kind == NumberingKind::Decimal && start != 1).then_some(start),
        });
        NumberingReference {
            instance,
            level: NumberingLevel::ZERO,
        }
    }

    pub(crate) fn into_parts(self) -> (Vec<AbstractNumberingPlan>, Vec<NumberingInstancePlan>) {
        (self.definitions, self.instances)
    }
}
