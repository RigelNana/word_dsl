use super::Text;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordRevisionId(u32);

impl WordRevisionId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordRevisionKind {
    Insert,
    Delete,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordRevision {
    id: WordRevisionId,
    kind: WordRevisionKind,
    author: Text,
    date: Option<Text>,
}

impl WordRevision {
    pub(crate) const fn new(
        id: WordRevisionId,
        kind: WordRevisionKind,
        author: Text,
        date: Option<Text>,
    ) -> Self {
        Self {
            id,
            kind,
            author,
            date,
        }
    }

    pub(crate) const fn id(&self) -> WordRevisionId {
        self.id
    }

    pub(crate) const fn kind(&self) -> WordRevisionKind {
        self.kind
    }

    pub(crate) fn author(&self) -> &str {
        self.author.as_str()
    }

    pub(crate) fn date(&self) -> Option<&str> {
        self.date.as_ref().map(Text::as_str)
    }
}
