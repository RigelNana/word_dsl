use super::*;
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Document {
    syntax: SyntaxNode,
}
impl Document {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Document).then_some(Self { syntax })
    }

    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.children().filter_map(Block::cast)
    }
    pub(crate) fn sections(&self) -> impl Iterator<Item = Section> + '_ {
        self.syntax.children().filter_map(Section::cast)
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
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Section {
    syntax: SyntaxNode,
}
impl Section {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Section).then_some(Self { syntax })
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
pub(crate) enum Block {
    Paragraph(Paragraph),
    Heading(Heading),
    List(ListBlock),
    Table(Table),
    Image(Image),
    Toc(Toc),
    Prose(ProseParagraph),
}
impl Block {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        match syntax.kind() {
            SyntaxKind::Paragraph => Some(Self::Paragraph(Paragraph { syntax })),
            SyntaxKind::Heading => Some(Self::Heading(Heading { syntax })),
            SyntaxKind::List => Some(Self::List(ListBlock { syntax })),
            SyntaxKind::Table => Some(Self::Table(Table { syntax })),
            SyntaxKind::Image => Some(Self::Image(Image { syntax })),
            SyntaxKind::Toc => Some(Self::Toc(Toc { syntax })),
            SyntaxKind::ProseParagraph => Some(Self::Prose(ProseParagraph { syntax })),
            _ => None,
        }
    }
    pub(crate) fn origin(&self) -> SourceSpan {
        match self {
            Self::Paragraph(value) => value.origin(),
            Self::Heading(value) => value.origin(),
            Self::List(value) => value.origin(),
            Self::Table(value) => value.origin(),
            Self::Image(value) => value.origin(),
            Self::Toc(value) => value.origin(),
            Self::Prose(value) => value.origin(),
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
    pub(crate) fn arguments(&self) -> impl Iterator<Item = NamedArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(NamedArgument::cast))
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
pub(crate) struct ListBlock {
    syntax: SyntaxNode,
}
impl ListBlock {
    pub(crate) fn is_markdown(&self) -> bool {
        !self
            .syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| token.kind() == SyntaxKind::ListKeyword)
    }

    pub(crate) fn kind_token(&self) -> Option<SyntaxToken> {
        if self.is_markdown() {
            return self.items().next().and_then(ListItem::marker_token);
        }
        self.argument("kind")
            .and_then(|argument| argument.value())
            .and_then(|value| value.scalar_token())
    }

    pub(crate) fn start_token(&self) -> Option<SyntaxToken> {
        if self.is_markdown() {
            return self.items().next().and_then(ListItem::ordered_start_token);
        }
        self.argument("start")
            .and_then(|argument| argument.value())
            .and_then(|value| value.scalar_token())
    }

    pub(crate) fn items(&self) -> impl Iterator<Item = ListItem> + '_ {
        self.syntax.children().filter_map(ListItem::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }

    fn argument(&self, name: &str) -> Option<NamedArgument> {
        self.syntax
            .descendants()
            .filter_map(NamedArgument::cast)
            .find(|argument| argument.name().is_some_and(|token| token.text() == name))
    }
}
pub(crate) struct ListItem {
    syntax: SyntaxNode,
}
impl ListItem {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::ListItem).then_some(Self { syntax })
    }

    pub(crate) fn content(&self) -> Option<InlineSequence> {
        self.syntax.children().find_map(InlineSequence::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }

    fn marker_token(self) -> Option<SyntaxToken> {
        self.syntax
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| {
                matches!(
                    token.kind(),
                    SyntaxKind::UnorderedListMarker | SyntaxKind::IntegerLiteral
                )
            })
    }

    fn ordered_start_token(self) -> Option<SyntaxToken> {
        self.syntax
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::IntegerLiteral)
    }
}
pub(crate) struct Table {
    syntax: SyntaxNode,
}
impl Table {
    pub(crate) fn arguments(&self) -> impl Iterator<Item = NamedArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(NamedArgument::cast))
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}
pub(crate) struct Image {
    syntax: SyntaxNode,
}
impl Image {
    pub(crate) fn arguments(&self) -> impl Iterator<Item = NamedArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(NamedArgument::cast))
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}
pub(crate) struct Toc {
    syntax: SyntaxNode,
}
impl Toc {
    pub(crate) fn arguments(&self) -> impl Iterator<Item = NamedArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(NamedArgument::cast))
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}
