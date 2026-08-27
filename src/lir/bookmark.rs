use crate::source::SourceSpan;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct WordBookmarkId(u32);

impl WordBookmarkId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct WordBookmarkName(u32);

impl WordBookmarkName {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32 + 1)
    }

    pub(crate) fn to_ooxml(self) -> String {
        format!("DslBookmark{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordBookmark {
    id: WordBookmarkId,
    name: WordBookmarkName,
    origin: SourceSpan,
}

impl WordBookmark {
    pub(crate) const fn generated(index: usize, origin: SourceSpan) -> Self {
        Self {
            id: WordBookmarkId::from_index(index),
            name: WordBookmarkName::from_index(index),
            origin,
        }
    }

    pub(crate) const fn id(self) -> WordBookmarkId {
        self.id
    }

    pub(crate) const fn name(self) -> WordBookmarkName {
        self.name
    }
}
