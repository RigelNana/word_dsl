use super::{
    Bookmark, BookmarkName, CharacterStyleId, CharacterStyleProperties, CiteInline, CommentRange,
    FontSize, ImageSizeSpec, InlineContentControl, InlineFieldIntent, NoteReference, RevisionRange,
    RgbColor,
};
use crate::math::MathExpr;
use crate::source::{SourceSpan, TextProvenance};

pub(crate) struct InlineSequence {
    items: Vec<Inline>,
}

impl InlineSequence {
    pub(crate) const fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub(crate) fn push(&mut self, inline: Inline) {
        match inline {
            Inline::Text(fragment) => self.push_text(fragment),
            styled => self.items.push(styled),
        }
    }

    pub(crate) fn push_generated_text(&mut self, text: &'static str) {
        self.push_text(TextFragment::generated(text));
    }

    pub(crate) fn into_items(self) -> Vec<Inline> {
        self.items
    }

    pub(crate) fn items_mut(&mut self) -> &mut Vec<Inline> {
        &mut self.items
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn push_text(&mut self, fragment: TextFragment) {
        if fragment.text.is_empty() {
            return;
        }
        if let Some(Inline::Text(previous)) = self.items.last_mut() {
            previous.append(fragment);
        } else {
            self.items.push(Inline::Text(fragment));
        }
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
    ContentControl(InlineContentControl),
    Bookmark(Bookmark),
    Comment(CommentRange),
    Revision(RevisionRange),
    Field(InlineFieldIntent),
    NoteReference(NoteReference),
    Break {
        kind: InlineBreakKind,
        origin: SourceSpan,
    },
    Tab {
        origin: SourceSpan,
    },
    Symbol(InlineSymbol),
    Link(Hyperlink),
    Image(InlineImage),
    Math(InlineMath),
    Cite(CiteInline),
}

pub(crate) struct InlineMath {
    expression: MathExpr,
    display: bool,
    font_size: Option<FontSize>,
    color: Option<RgbColor>,
    origin: SourceSpan,
}

impl InlineMath {
    pub(crate) const fn new(
        expression: MathExpr,
        display: bool,
        font_size: Option<FontSize>,
        color: Option<RgbColor>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            expression,
            display,
            font_size,
            color,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        MathExpr,
        bool,
        Option<FontSize>,
        Option<RgbColor>,
        SourceSpan,
    ) {
        (
            self.expression,
            self.display,
            self.font_size,
            self.color,
            self.origin,
        )
    }
}

pub(crate) struct InlineSymbol {
    font: TextFragment,
    char_code: u16,
    origin: SourceSpan,
}

impl InlineSymbol {
    pub(crate) const fn new(font: TextFragment, char_code: u16, origin: SourceSpan) -> Self {
        Self {
            font,
            char_code,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (TextFragment, u16, SourceSpan) {
        (self.font, self.char_code, self.origin)
    }
}

pub(crate) struct InlineImage {
    source: String,
    source_origin: SourceSpan,
    size: ImageSizeSpec,
    alt_text: TextFragment,
    origin: SourceSpan,
}

impl InlineImage {
    pub(crate) const fn new(
        source: String,
        source_origin: SourceSpan,
        size: ImageSizeSpec,
        alt_text: TextFragment,
        origin: SourceSpan,
    ) -> Self {
        Self {
            source,
            source_origin,
            size,
            alt_text,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (String, SourceSpan, ImageSizeSpec, TextFragment, SourceSpan) {
        (
            self.source,
            self.source_origin,
            self.size,
            self.alt_text,
            self.origin,
        )
    }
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
    Url(TextFragment),
    Bookmark(BookmarkName),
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

    pub(crate) fn content_mut(&mut self) -> &mut InlineSequence {
        &mut self.content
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
    pub(crate) const fn from_source(
        text: String,
        provenance: TextProvenance,
        origin: SourceSpan,
    ) -> Self {
        Self {
            text,
            provenance,
            origin: Some(origin),
        }
    }

    fn generated(text: &'static str) -> Self {
        Self {
            text: text.to_owned(),
            provenance: TextProvenance::new(),
            origin: None,
        }
    }

    pub(crate) fn into_parts(self) -> (String, TextProvenance, Option<SourceSpan>) {
        (self.text, self.provenance, self.origin)
    }

    fn append(&mut self, fragment: Self) {
        let output_start = self.text.len();
        self.text.push_str(&fragment.text);
        self.provenance
            .append_shifted(output_start, fragment.provenance);
        self.origin = match (self.origin, fragment.origin) {
            (Some(left), Some(right)) => Some(left.cover(right)),
            (Some(origin), None) | (None, Some(origin)) => Some(origin),
            (None, None) => None,
        };
    }
}
