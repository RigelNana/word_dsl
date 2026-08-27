use indexmap::IndexMap;

use crate::source::SourceSpan;

use super::InlineSequence;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct HirBookmarkId(u32);

impl HirBookmarkId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

pub(crate) struct BookmarkSymbol {
    name: String,
    origin: SourceSpan,
}

impl BookmarkSymbol {
    pub(crate) const fn new(name: String, origin: SourceSpan) -> Self {
        Self { name, origin }
    }

    pub(crate) const fn name(&self) -> &str {
        self.name.as_str()
    }

    pub(crate) fn into_parts(self) -> (String, SourceSpan) {
        (self.name, self.origin)
    }
}

pub(crate) struct SymbolCatalog {
    bookmarks: Vec<BookmarkSymbol>,
    bookmark_by_name: IndexMap<String, HirBookmarkId>,
}

impl SymbolCatalog {
    pub(crate) fn new(bookmarks: Vec<BookmarkSymbol>) -> Self {
        let bookmark_by_name = bookmarks
            .iter()
            .enumerate()
            .map(|(index, bookmark)| (bookmark.name().to_owned(), HirBookmarkId::from_index(index)))
            .collect();
        Self {
            bookmarks,
            bookmark_by_name,
        }
    }

    pub(crate) fn resolve_bookmark(&self, name: &str) -> Option<HirBookmarkId> {
        self.bookmark_by_name.get(name).copied()
    }

    pub(crate) fn into_bookmarks(self) -> Vec<BookmarkSymbol> {
        self.bookmarks
    }
}

pub(crate) struct Bookmark {
    id: HirBookmarkId,
    content: InlineSequence,
    origin: SourceSpan,
}

impl Bookmark {
    pub(crate) const fn new(
        id: HirBookmarkId,
        content: InlineSequence,
        origin: SourceSpan,
    ) -> Self {
        Self {
            id,
            content,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (HirBookmarkId, InlineSequence, SourceSpan) {
        (self.id, self.content, self.origin)
    }
}
