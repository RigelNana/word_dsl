use super::{DocumentBlock, ImageHandle, document};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordNoteKind {
    Footnote,
    Endnote,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct WordNoteId(i32);

impl WordNoteId {
    pub(crate) const SEPARATOR: Self = Self(-1);
    pub(crate) const CONTINUATION_SEPARATOR: Self = Self(0);

    pub(crate) const fn from_user_index(index: usize) -> Self {
        Self(index as i32 + 1)
    }

    pub(crate) const fn value(self) -> i32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NoteReference {
    kind: WordNoteKind,
    note: WordNoteId,
}

impl NoteReference {
    pub(crate) const fn new(kind: WordNoteKind, note: WordNoteId) -> Self {
        Self { kind, note }
    }

    pub(crate) const fn kind(self) -> WordNoteKind {
        self.kind
    }

    pub(crate) const fn note(self) -> WordNoteId {
        self.note
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum WordNoteBody {
    Separator,
    ContinuationSeparator,
    Content(Vec<DocumentBlock>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordNote {
    id: WordNoteId,
    body: WordNoteBody,
}

impl WordNote {
    pub(crate) const fn separator() -> Self {
        Self {
            id: WordNoteId::SEPARATOR,
            body: WordNoteBody::Separator,
        }
    }

    pub(crate) const fn continuation_separator() -> Self {
        Self {
            id: WordNoteId::CONTINUATION_SEPARATOR,
            body: WordNoteBody::ContinuationSeparator,
        }
    }

    pub(crate) const fn content(id: WordNoteId, blocks: Vec<DocumentBlock>) -> Self {
        Self {
            id,
            body: WordNoteBody::Content(blocks),
        }
    }

    pub(crate) const fn id(&self) -> WordNoteId {
        self.id
    }

    pub(crate) const fn body(&self) -> &WordNoteBody {
        &self.body
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordNotes {
    kind: WordNoteKind,
    entries: Vec<WordNote>,
}

impl WordNotes {
    pub(crate) fn new(kind: WordNoteKind, mut content: Vec<WordNote>) -> Self {
        let mut entries = Vec::with_capacity(content.len() + 2);
        entries.push(WordNote::separator());
        entries.push(WordNote::continuation_separator());
        entries.append(&mut content);
        Self { kind, entries }
    }

    pub(crate) const fn kind(&self) -> WordNoteKind {
        self.kind
    }

    pub(crate) fn entries(&self) -> &[WordNote] {
        &self.entries
    }

    pub(crate) fn image_handles(&self) -> impl Iterator<Item = ImageHandle> + '_ {
        self.entries.iter().flat_map(|entry| match entry.body() {
            WordNoteBody::Content(blocks) => document::block_image_handles(blocks),
            WordNoteBody::Separator | WordNoteBody::ContinuationSeparator => {
                document::block_image_handles(&[])
            }
        })
    }

    pub(crate) fn external_hyperlinks(&self) -> Vec<super::Text> {
        let mut urls = Vec::new();
        for entry in &self.entries {
            if let WordNoteBody::Content(blocks) = entry.body() {
                DocumentBlock::collect_external_hyperlinks(blocks, &mut urls);
            }
        }
        urls
    }

    pub(crate) fn requires_field_update(&self) -> bool {
        self.entries.iter().any(|entry| match entry.body() {
            WordNoteBody::Content(blocks) => document::blocks_require_field_update(blocks),
            WordNoteBody::Separator | WordNoteBody::ContinuationSeparator => false,
        })
    }
}
