use super::*;
pub(crate) struct ProseParagraph {
    pub(super) syntax: SyntaxNode,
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
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    Field(FieldInterpolation),
    Underline(InlineSpan),
    Superscript(InlineSpan),
    Subscript(InlineSpan),
    Strikethrough(InlineSpan),
}
impl Inline {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        match syntax.kind() {
            SyntaxKind::InlineText => Some(Self::Text(InlineText { syntax })),
            SyntaxKind::Strong => Some(Self::Strong(InlineSpan { syntax })),
            SyntaxKind::Emphasis => Some(Self::Emphasis(InlineSpan { syntax })),
            SyntaxKind::FieldInterpolation => Some(Self::Field(FieldInterpolation { syntax })),
            SyntaxKind::Underline => Some(Self::Underline(InlineSpan { syntax })),
            SyntaxKind::Superscript => Some(Self::Superscript(InlineSpan { syntax })),
            SyntaxKind::Subscript => Some(Self::Subscript(InlineSpan { syntax })),
            SyntaxKind::Strikethrough => Some(Self::Strikethrough(InlineSpan { syntax })),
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
pub(crate) struct FieldInterpolation {
    syntax: SyntaxNode,
}
impl FieldInterpolation {
    pub(crate) fn call(&self) -> Option<FieldCall> {
        self.syntax.children().find_map(FieldCall::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}
pub(crate) struct FieldCall {
    syntax: SyntaxNode,
}
impl FieldCall {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::FieldCall).then_some(Self { syntax })
    }

    pub(crate) fn identifiers(&self) -> impl Iterator<Item = SyntaxToken> + '_ {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn arguments(&self) -> impl Iterator<Item = NamedArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(NamedArgument::cast))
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
