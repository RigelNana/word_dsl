use super::{
    Bookmark, CharacterStyleId, CharacterStyleProperties, CommentRange, HirBookmarkId,
    InlineContentControl, InlineFieldIntent, NoteReference, RevisionRange,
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
        style: Option<CharacterStyleId>,
        properties: CharacterStyleProperties,
        content: InlineSequence,
        origin: SourceSpan,
    },
    Bookmark(Bookmark),
    Comment(CommentRange),
    Revision(RevisionRange),
    Field(InlineFieldIntent),
    NoteReference(NoteReference),
    ContentControl(InlineContentControl),
    Break {
        kind: InlineBreakKind,
        origin: SourceSpan,
    },
    Tab {
        origin: SourceSpan,
    },
    Link(Hyperlink),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BreakClear {
    None,
    Left,
    Right,
    All,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InlineBreakKind {
    Line { clear: Option<BreakClear> },
    Page,
    Column,
}

pub(crate) enum LinkTarget {
    External(TextFragment),
    Internal(HirBookmarkId),
}

pub(crate) struct Hyperlink {
    target: LinkTarget,
    tooltip: Option<TextFragment>,
    content: InlineSequence,
    origin: SourceSpan,
}

impl Hyperlink {
    pub(crate) const fn new(
        target: LinkTarget,
        tooltip: Option<TextFragment>,
        content: InlineSequence,
        origin: SourceSpan,
    ) -> Self {
        Self {
            target,
            tooltip,
            content,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (LinkTarget, Option<TextFragment>, InlineSequence, SourceSpan) {
        (self.target, self.tooltip, self.content, self.origin)
    }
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
