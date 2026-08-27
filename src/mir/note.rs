use crate::source::SourceSpan;

use super::StoryId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NoteKind {
    Footnote,
    Endnote,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct MirNoteId(u32);

impl MirNoteId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NoteReference {
    note: MirNoteId,
}

impl NoteReference {
    pub(crate) const fn new(note: MirNoteId) -> Self {
        Self { note }
    }

    pub(crate) const fn note(self) -> MirNoteId {
        self.note
    }
}

pub(crate) struct Note {
    kind: NoteKind,
    story: StoryId,
    origin: SourceSpan,
}

impl Note {
    pub(crate) const fn new(kind: NoteKind, story: StoryId, origin: SourceSpan) -> Self {
        Self {
            kind,
            story,
            origin,
        }
    }

    pub(crate) const fn into_parts(self) -> (NoteKind, StoryId, SourceSpan) {
        (self.kind, self.story, self.origin)
    }
}

pub(crate) struct NoteCatalog {
    notes: Vec<Note>,
}

impl NoteCatalog {
    pub(crate) const fn new() -> Self {
        Self { notes: Vec::new() }
    }

    pub(crate) fn register(&mut self, note: Note) -> MirNoteId {
        let id = MirNoteId::from_index(self.notes.len());
        self.notes.push(note);
        id
    }

    pub(crate) fn into_notes(self) -> Vec<Note> {
        self.notes
    }
}
