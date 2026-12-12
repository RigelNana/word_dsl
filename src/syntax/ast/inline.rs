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

#[derive(Clone)]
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

    pub(crate) fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
}

pub(crate) enum Inline {
    Text(InlineText),
    Strong(InlineSpan),
    Emphasis(InlineSpan),
    Field(FieldInterpolation),
    Value(ValueInterpolation),
    Bookmark(Bookmark),
    Comment(Comment),
    Revision(Revision),
    Note(Note),
    Underline(InlineSpan),
    Superscript(InlineSpan),
    Subscript(InlineSpan),
    Strikethrough(InlineSpan),
    Span(Span),
    ContentControl(InlineContentControl),
    Break(InlineBreak),
    Tab(InlineTab),
    Symbol(InlineSymbol),
    Link(Link),
    Image(Image),
    Math(InlineMath),
    Cite(CiteInline),
}

impl Inline {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        match syntax.kind() {
            SyntaxKind::InlineText => Some(Self::Text(InlineText { syntax })),
            SyntaxKind::Strong => Some(Self::Strong(InlineSpan { syntax })),
            SyntaxKind::Emphasis => Some(Self::Emphasis(InlineSpan { syntax })),
            SyntaxKind::FieldInterpolation => Some(Self::Field(FieldInterpolation { syntax })),
            SyntaxKind::ValueInterpolation => Some(Self::Value(ValueInterpolation { syntax })),
            SyntaxKind::Note => Some(Self::Note(Note { syntax })),
            SyntaxKind::Bookmark => Some(Self::Bookmark(Bookmark { syntax })),
            SyntaxKind::Comment => Some(Self::Comment(Comment { syntax })),
            SyntaxKind::Revision => Some(Self::Revision(Revision { syntax })),
            SyntaxKind::Underline => Some(Self::Underline(InlineSpan { syntax })),
            SyntaxKind::Superscript => Some(Self::Superscript(InlineSpan { syntax })),
            SyntaxKind::Subscript => Some(Self::Subscript(InlineSpan { syntax })),
            SyntaxKind::Strikethrough => Some(Self::Strikethrough(InlineSpan { syntax })),
            SyntaxKind::Span => Some(Self::Span(Span { syntax })),
            SyntaxKind::ContentControl => {
                Some(Self::ContentControl(InlineContentControl { syntax }))
            }
            SyntaxKind::InlineBreak => Some(Self::Break(InlineBreak { syntax })),
            SyntaxKind::InlineTab => Some(Self::Tab(InlineTab { syntax })),
            SyntaxKind::InlineSymbol => Some(Self::Symbol(InlineSymbol { syntax })),
            SyntaxKind::Link => Some(Self::Link(Link { syntax })),
            SyntaxKind::Image => Image::cast(syntax).map(Self::Image),
            SyntaxKind::InlineMath => Some(Self::Math(InlineMath { syntax })),
            SyntaxKind::Cite => Some(Self::Cite(CiteInline { syntax })),
            _ => None,
        }
    }
}

pub(crate) struct InlineContentControl {
    syntax: SyntaxNode,
}

impl InlineContentControl {
    pub(crate) fn kind_token(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .nth(1)
    }

    pub(crate) fn arguments(&self) -> impl Iterator<Item = NamedArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(NamedArgument::cast))
    }

    pub(crate) fn content(&self) -> Option<InlineSequence> {
        self.syntax.children().find_map(InlineSequence::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct InlineText {
    syntax: SyntaxNode,
}

pub(crate) struct CiteInline {
    syntax: SyntaxNode,
}

impl CiteInline {
    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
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

pub(crate) struct ValueInterpolation {
    syntax: SyntaxNode,
}

impl ValueInterpolation {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::ValueInterpolation).then_some(Self { syntax })
    }

    pub(crate) fn expression(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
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

    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }
}

pub(crate) struct Note {
    syntax: SyntaxNode,
}

impl Note {
    pub(crate) fn kind_token(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn arguments(&self) -> impl Iterator<Item = NamedArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(NamedArgument::cast))
    }

    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.children().filter_map(Block::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct InlineBreak {
    syntax: SyntaxNode,
}

impl InlineBreak {
    pub(crate) fn kind_token(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct InlineTab {
    syntax: SyntaxNode,
}

impl InlineTab {
    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct InlineSymbol {
    syntax: SyntaxNode,
}

impl InlineSymbol {
    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct Link {
    syntax: SyntaxNode,
}

impl Link {
    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }

    pub(crate) fn content(&self) -> Option<InlineSequence> {
        self.syntax.children().find_map(InlineSequence::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct Bookmark {
    syntax: SyntaxNode,
}

impl Bookmark {
    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }

    pub(crate) fn content(&self) -> Option<InlineSequence> {
        self.syntax.children().find_map(InlineSequence::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct Comment {
    syntax: SyntaxNode,
}

impl Comment {
    pub(crate) fn arguments(&self) -> impl Iterator<Item = NamedArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(NamedArgument::cast))
    }

    pub(crate) fn content(&self) -> Option<InlineSequence> {
        self.syntax.children().find_map(InlineSequence::cast)
    }

    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.children().filter_map(Block::cast)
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

pub(crate) struct Revision {
    syntax: SyntaxNode,
}

impl Revision {
    pub(crate) fn kind_token(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn arguments(&self) -> impl Iterator<Item = NamedArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(NamedArgument::cast))
    }

    pub(crate) fn content(&self) -> Option<InlineSequence> {
        self.syntax.children().find_map(InlineSequence::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct Span {
    syntax: SyntaxNode,
}

impl Span {
    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }

    pub(crate) fn content(&self) -> Option<InlineSequence> {
        self.syntax.children().find_map(InlineSequence::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct InlineMath {
    syntax: SyntaxNode,
}

impl InlineMath {
    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }

    pub(crate) fn content_token(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::MathContent)
    }

    pub(crate) fn has_body(&self) -> bool {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| matches!(token.kind(), SyntaxKind::LeftBracket | SyntaxKind::Dollar))
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}
