#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NumberingKind {
    Bullet,
    Decimal,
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct AbstractNumbering {
    id: AbstractNumberId,
    kind: NumberingKind,
}

impl AbstractNumbering {
    pub(crate) const fn new(id: AbstractNumberId, kind: NumberingKind) -> Self {
        Self { id, kind }
    }

    pub(crate) const fn id(self) -> AbstractNumberId {
        self.id
    }

    pub(crate) const fn kind(self) -> NumberingKind {
        self.kind
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NumberingInstance {
    id: NumberId,
    definition: AbstractNumberId,
    start_override: Option<u32>,
}

impl NumberingInstance {
    pub(crate) const fn new(
        id: NumberId,
        definition: AbstractNumberId,
        start_override: Option<u32>,
    ) -> Self {
        Self {
            id,
            definition,
            start_override,
        }
    }

    pub(crate) const fn id(self) -> NumberId {
        self.id
    }

    pub(crate) const fn definition(self) -> AbstractNumberId {
        self.definition
    }

    pub(crate) const fn start_override(self) -> Option<u32> {
        self.start_override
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
