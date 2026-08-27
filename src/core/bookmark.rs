use indexmap::IndexMap;

use crate::source::SourceSpan;

use super::InlineSequence;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct CoreBookmarkId(u32);

impl CoreBookmarkId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BookmarkName {
    value: String,
    origin: SourceSpan,
}

impl BookmarkName {
    pub(crate) const fn new(value: String, origin: SourceSpan) -> Self {
        Self { value, origin }
    }

    pub(crate) const fn value(&self) -> &str {
        self.value.as_str()
    }

    pub(crate) const fn origin(&self) -> SourceSpan {
        self.origin
    }

    pub(crate) fn into_parts(self) -> (String, SourceSpan) {
        (self.value, self.origin)
    }
}

pub(crate) struct Bookmark {
    id: CoreBookmarkId,
    content: InlineSequence,
    origin: SourceSpan,
}

impl Bookmark {
    pub(crate) const fn new(
        id: CoreBookmarkId,
        content: InlineSequence,
        origin: SourceSpan,
    ) -> Self {
        Self {
            id,
            content,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (CoreBookmarkId, InlineSequence, SourceSpan) {
        (self.id, self.content, self.origin)
    }
}

#[derive(Default)]
pub(crate) struct BookmarkCatalog {
    origins: Vec<SourceSpan>,
    by_name: IndexMap<String, CoreBookmarkId>,
}

impl BookmarkCatalog {
    pub(crate) fn register(
        &mut self,
        name: BookmarkName,
    ) -> Result<CoreBookmarkId, CoreBookmarkId> {
        let (name, origin) = name.into_parts();
        if let Some(id) = self.by_name.get(&name).copied() {
            return Err(id);
        }
        let id = CoreBookmarkId::from_index(self.origins.len());
        self.by_name.insert(name, id);
        self.origins.push(origin);
        Ok(id)
    }

    pub(crate) fn into_symbols(self) -> Vec<(String, SourceSpan)> {
        debug_assert_eq!(self.by_name.len(), self.origins.len());
        self.by_name.into_keys().zip(self.origins).collect()
    }
}
