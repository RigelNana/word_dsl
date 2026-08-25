use super::{SyntaxKind, SyntaxNode, SyntaxToken};
use crate::source::SourceSpan;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Metadata {
    syntax: SyntaxNode,
}

impl Metadata {
    pub(super) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Metadata).then_some(Self { syntax })
    }

    pub(crate) fn properties(&self) -> impl Iterator<Item = MetadataProperty> + '_ {
        self.syntax.children().filter_map(MetadataProperty::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct MetadataProperty {
    syntax: SyntaxNode,
}

impl MetadataProperty {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::MetadataProperty).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn value(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Theme {
    syntax: SyntaxNode,
}

impl Theme {
    pub(super) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Theme).then_some(Self { syntax })
    }

    pub(crate) fn properties(&self) -> impl Iterator<Item = ThemeProperty> + '_ {
        self.syntax.children().filter_map(ThemeProperty::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct ThemeProperty {
    syntax: SyntaxNode,
}

impl ThemeProperty {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::ThemeProperty).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn value(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Style {
    syntax: SyntaxNode,
}

impl Style {
    pub(super) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Style).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.identifiers().next()
    }

    pub(crate) fn kind_token(&self) -> Option<SyntaxToken> {
        self.identifiers().nth(1)
    }

    pub(crate) fn properties(&self) -> impl Iterator<Item = StyleProperty> + '_ {
        self.syntax.children().filter_map(StyleProperty::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }

    fn identifiers(&self) -> impl Iterator<Item = SyntaxToken> + '_ {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
    }
}

pub(crate) struct StyleProperty {
    syntax: SyntaxNode,
}

impl StyleProperty {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::StyleProperty).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn value(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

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
    fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    fn cast(syntax: SyntaxNode) -> Option<Self> {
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
        self.syntax.descendants().filter_map(NamedArgument::cast)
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

pub(crate) struct NamedArgument {
    syntax: SyntaxNode,
}

impl NamedArgument {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::NamedArgument).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn value(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct Expression {
    syntax: SyntaxNode,
}

impl Expression {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Expression).then_some(Self { syntax })
    }

    pub(crate) fn scalar_token(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| {
                matches!(
                    token.kind(),
                    SyntaxKind::Identifier
                        | SyntaxKind::IntegerLiteral
                        | SyntaxKind::DecimalLiteral
                        | SyntaxKind::StringLiteral
                        | SyntaxKind::ColorLiteral
                        | SyntaxKind::LengthLiteral
                )
            })
    }

    pub(crate) fn is_negative(&self) -> bool {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| token.kind() == SyntaxKind::Minus)
    }

    pub(crate) fn list(&self) -> Option<ListExpression> {
        self.syntax.children().find_map(ListExpression::cast)
    }

    pub(crate) fn record(&self) -> Option<RecordExpression> {
        self.syntax.children().find_map(RecordExpression::cast)
    }
    pub(crate) fn qualified_name(&self) -> Option<Vec<SyntaxToken>> {
        let expression = self
            .syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::QualifiedNameExpression)?;
        Some(
            expression
                .children_with_tokens()
                .filter_map(|element| element.into_token())
                .filter(|token| token.kind() == SyntaxKind::Identifier)
                .collect(),
        )
    }

    pub(crate) fn integer_range(&self) -> Option<IntegerRangeExpression> {
        self.syntax
            .children()
            .find_map(IntegerRangeExpression::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct ListExpression {
    syntax: SyntaxNode,
}

impl ListExpression {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::ListExpression).then_some(Self { syntax })
    }

    pub(crate) fn items(&self) -> impl Iterator<Item = Expression> + '_ {
        self.syntax.children().filter_map(Expression::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct RecordExpression {
    syntax: SyntaxNode,
}

impl RecordExpression {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::RecordExpression).then_some(Self { syntax })
    }

    pub(crate) fn arguments(&self) -> impl Iterator<Item = NamedArgument> + '_ {
        self.syntax.children().filter_map(NamedArgument::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}
pub(crate) struct IntegerRangeExpression {
    syntax: SyntaxNode,
}

impl IntegerRangeExpression {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::IntegerRangeExpression).then_some(Self { syntax })
    }

    pub(crate) fn bounds(&self) -> Option<(SyntaxToken, SyntaxToken)> {
        let mut bounds = self
            .syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::IntegerLiteral);
        Some((bounds.next()?, bounds.next()?))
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
    Field(FieldInterpolation),
    Underline(InlineSpan),
    Superscript(InlineSpan),
    Subscript(InlineSpan),
    Strikethrough(InlineSpan),
}

impl Inline {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    fn cast(syntax: SyntaxNode) -> Option<Self> {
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
