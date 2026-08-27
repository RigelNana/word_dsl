use super::{
    Bookmark, CharacterStyleId, CommentRange, InlineContentControl, InlineFieldIntent,
    NoteReference, RevisionRange,
};
use crate::source::{SourceSpan, TextProvenance};

pub(crate) struct InlineSequence {
    items: Vec<Inline>,
}

impl InlineSequence {
    pub(crate) const fn new(items: Vec<Inline>) -> Self {
        Self { items }
    }

    pub(crate) fn into_items(self) -> Vec<Inline> {
        self.items
    }
}

pub(crate) enum Inline {
    Text(TextFragment),
    Strong {
        content: InlineSequence,
        origin: SourceSpan,
    },
    Emphasis {
        content: InlineSequence,
        origin: SourceSpan,
    },
    Underline {
        content: InlineSequence,
        origin: SourceSpan,
    },
    Superscript {
        content: InlineSequence,
        origin: SourceSpan,
    },
    Subscript {
        content: InlineSequence,
        origin: SourceSpan,
    },
    Strikethrough {
        content: InlineSequence,
        origin: SourceSpan,
    },
    Span {
        style: CharacterStyleId,
        content: InlineSequence,
        origin: SourceSpan,
    },
    Bookmark(Bookmark),
    Comment(CommentRange),
    Revision(RevisionRange),
    Field(InlineFieldIntent),
    NoteReference(NoteReference),
    ContentControl(InlineContentControl),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TextFragment {
    text: String,
    provenance: TextProvenance,
    origin: Option<SourceSpan>,
}

impl TextFragment {
    pub(crate) const fn new(
        text: String,
        provenance: TextProvenance,
        origin: Option<SourceSpan>,
    ) -> Self {
        Self {
            text,
            provenance,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (String, TextProvenance, Option<SourceSpan>) {
        (self.text, self.provenance, self.origin)
    }
}
