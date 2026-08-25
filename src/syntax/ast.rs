use super::{SyntaxKind, SyntaxNode, SyntaxToken};
use crate::source::SourceSpan;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Document {
    syntax: SyntaxNode,
}

impl Document {
    pub(super) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Document).then_some(Self { syntax })
    }

    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.children().filter_map(Block::cast)
    }

    pub(crate) fn is_explicit(&self) -> bool {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| token.kind() == SyntaxKind::DocumentKeyword)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) enum Block {
    Paragraph(Paragraph),
    Heading(Heading),
    Prose(ProseParagraph),
}

impl Block {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        match syntax.kind() {
            SyntaxKind::Paragraph => Some(Self::Paragraph(Paragraph { syntax })),
            SyntaxKind::Heading => Some(Self::Heading(Heading { syntax })),
            SyntaxKind::ProseParagraph => Some(Self::Prose(ProseParagraph { syntax })),
            _ => None,
        }
    }
}

pub(crate) struct Paragraph {
    syntax: SyntaxNode,
}

impl Paragraph {
    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }

    pub(crate) fn content(&self) -> Option<InlineSequence> {
        self.syntax.children().find_map(InlineSequence::cast)
    }
}

pub(crate) struct Heading {
    syntax: SyntaxNode,
}

impl Heading {
    pub(crate) fn is_markdown(&self) -> bool {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| token.kind() == SyntaxKind::HeadingMarker)
    }

    pub(crate) fn level_token(&self) -> Option<SyntaxToken> {
        self.syntax
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| {
                matches!(
                    token.kind(),
                    SyntaxKind::HeadingMarker | SyntaxKind::IntegerLiteral
                )
            })
    }

    pub(crate) fn content(&self) -> Option<InlineSequence> {
        self.syntax.children().find_map(InlineSequence::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct ProseParagraph {
    syntax: SyntaxNode,
}

impl ProseParagraph {
    pub(crate) fn lines(&self) -> impl Iterator<Item = ProseLine> + '_ {
        self.syntax.children().filter_map(ProseLine::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct ProseLine {
    syntax: SyntaxNode,
}

impl ProseLine {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        matches!(
            syntax.kind(),
            SyntaxKind::ProseLine | SyntaxKind::EscapedProseLine
        )
        .then_some(Self { syntax })
    }

    pub(crate) fn is_escaped(&self) -> bool {
        self.syntax.kind() == SyntaxKind::EscapedProseLine
    }

    pub(crate) fn content(&self) -> Option<InlineSequence> {
        self.syntax.children().find_map(InlineSequence::cast)
    }
}

pub(crate) struct InlineSequence {
    syntax: SyntaxNode,
}

impl InlineSequence {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::InlineSequence).then_some(Self { syntax })
    }

    pub(crate) fn items(&self) -> impl Iterator<Item = Inline> + '_ {
        self.syntax.children().filter_map(Inline::cast)
    }
}

pub(crate) enum Inline {
    Text(InlineText),
    Strong(InlineSpan),
    Emphasis(InlineSpan),
}

impl Inline {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        match syntax.kind() {
            SyntaxKind::InlineText => Some(Self::Text(InlineText { syntax })),
            SyntaxKind::Strong => Some(Self::Strong(InlineSpan { syntax })),
            SyntaxKind::Emphasis => Some(Self::Emphasis(InlineSpan { syntax })),
            _ => None,
        }
    }
}

pub(crate) struct InlineText {
    syntax: SyntaxNode,
}

impl InlineText {
    pub(crate) fn tokens(&self) -> impl Iterator<Item = SyntaxToken> + '_ {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct InlineSpan {
    syntax: SyntaxNode,
}

impl InlineSpan {
    pub(crate) fn content(&self) -> Option<InlineSequence> {
        self.syntax.children().find_map(InlineSequence::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}
