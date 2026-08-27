use crate::source::SourceSpan;

use super::HirFlowId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NoteKind {
    Footnote,
    Endnote,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct HirNoteId(u32);

impl HirNoteId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NoteReference {
    note: HirNoteId,
    origin: SourceSpan,
}

impl NoteReference {
    pub(crate) const fn new(note: HirNoteId, origin: SourceSpan) -> Self {
        Self { note, origin }
    }

    pub(crate) const fn note(self) -> HirNoteId {
        self.note
    }

    pub(crate) const fn origin(self) -> SourceSpan {
        self.origin
    }
}

pub(crate) struct Note {
    kind: NoteKind,
    content: HirFlowId,
    origin: SourceSpan,
}

impl Note {
    pub(crate) const fn new(kind: NoteKind, content: HirFlowId, origin: SourceSpan) -> Self {
        Self {
            kind,
            content,
            origin,
        }
    }

    pub(crate) const fn into_parts(self) -> (NoteKind, HirFlowId, SourceSpan) {
        (self.kind, self.content, self.origin)
    }
}

pub(crate) struct NoteCatalog {
    notes: Vec<Note>,
}

impl NoteCatalog {
    pub(crate) const fn new() -> Self {
        Self { notes: Vec::new() }
    }

    pub(crate) fn register(&mut self, note: Note) -> HirNoteId {
        let id = HirNoteId::from_index(self.notes.len());
        self.notes.push(note);
        id
    }

    pub(crate) fn into_notes(self) -> Vec<Note> {
        self.notes
    }
}
