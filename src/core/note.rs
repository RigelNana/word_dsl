use crate::source::SourceSpan;

use super::Block;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NoteKind {
    Footnote,
    Endnote,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct CoreNoteId(u32);

impl CoreNoteId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NoteReference {
    note: CoreNoteId,
    origin: SourceSpan,
}

impl NoteReference {
    pub(crate) const fn new(note: CoreNoteId, origin: SourceSpan) -> Self {
        Self { note, origin }
    }

    pub(crate) const fn note(self) -> CoreNoteId {
        self.note
    }

    pub(crate) const fn origin(self) -> SourceSpan {
        self.origin
    }
}

pub(crate) struct Note {
    kind: NoteKind,
    blocks: Vec<Block>,
    origin: SourceSpan,
}

impl Note {
    pub(crate) const fn new(kind: NoteKind, blocks: Vec<Block>, origin: SourceSpan) -> Self {
        Self {
            kind,
            blocks,
            origin,
        }
    }

    pub(crate) fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }

    pub(crate) fn into_parts(self) -> (NoteKind, Vec<Block>, SourceSpan) {
        (self.kind, self.blocks, self.origin)
    }
}

#[derive(Default)]
pub(crate) struct NoteCatalog {
    notes: Vec<Note>,
}

impl NoteCatalog {
    pub(crate) const fn new() -> Self {
        Self { notes: Vec::new() }
    }
    pub(crate) fn register(&mut self, note: Note) -> CoreNoteId {
        let id = CoreNoteId::from_index(self.notes.len());
        self.notes.push(note);
        id
    }

    pub(crate) fn notes_mut(&mut self) -> &mut [Note] {
        &mut self.notes
    }

    pub(crate) fn into_notes(self) -> Vec<Note> {
        self.notes
    }
}
