use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Document {
    syntax: SyntaxNode,
}

impl Document {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Document).then_some(Self { syntax })
    }

    #[cfg(test)]
    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax
            .children()
            .filter(|child| {
                !matches!(
                    child.kind(),
                    SyntaxKind::Section | SyntaxKind::Header | SyntaxKind::Footer
                )
            })
            .filter_map(Block::cast)
    }

    pub(crate) fn top_level_blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.children().filter_map(Block::cast)
    }

    #[cfg(test)]
    pub(crate) fn sections(&self) -> impl Iterator<Item = Section> + '_ {
        self.syntax.children().filter_map(Section::cast)
    }

    pub(crate) fn is_explicit(&self) -> bool {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| token.kind() == SyntaxKind::At)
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
    #[cfg(test)]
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

    #[cfg(test)]
    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax
            .children()
            .filter(|child| !matches!(child.kind(), SyntaxKind::Header | SyntaxKind::Footer))
            .filter_map(Block::cast)
    }

    pub(crate) fn all_blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.children().filter_map(Block::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HeaderFooter {
    syntax: SyntaxNode,
}

impl HeaderFooter {
    pub(crate) fn is_header(&self) -> bool {
        self.syntax.kind() == SyntaxKind::Header
    }

    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }

    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.children().filter_map(Block::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct BreakBlock {
    syntax: SyntaxNode,
}

impl BreakBlock {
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

pub(crate) enum Block {
    Section(Section),
    HeaderFooter(HeaderFooter),
    Paragraph(Paragraph),
    Heading(Heading),
    List(ListBlock),
    Table(Table),
    Image(Image),
    Textbox(Textbox),
    Math(MathBlock),
    Code(CodeBlock),
    Toc(Toc),
    Caption(CaptionBlock),
    Bibliography(BibliographyBlock),
    Break(BreakBlock),
    ContentControl(BlockContentControl),
    ProseScope(ProseScope),
    Prose(ProseParagraph),
    If(IfBlock),
    For(ForBlock),
    Match(MatchBlock),
    Call(BlockCall),
    Include(IncludeDirective),
    Children(ChildrenDirective),
}

impl Clone for Block {
    fn clone(&self) -> Self {
        Self::cast(self.syntax().clone())
            .expect("block syntax always casts to its original variant")
    }
}

impl Block {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        match syntax.kind() {
            SyntaxKind::Section => Some(Self::Section(Section { syntax })),
            SyntaxKind::Header | SyntaxKind::Footer => {
                Some(Self::HeaderFooter(HeaderFooter { syntax }))
            }
            SyntaxKind::Paragraph => Some(Self::Paragraph(Paragraph { syntax })),
            SyntaxKind::Heading => Some(Self::Heading(Heading { syntax })),
            SyntaxKind::List => Some(Self::List(ListBlock { syntax })),
            SyntaxKind::Table => Some(Self::Table(Table { syntax })),
            SyntaxKind::Image => Some(Self::Image(Image { syntax })),
            SyntaxKind::Textbox => Some(Self::Textbox(Textbox { syntax })),
            SyntaxKind::MathBlock => Some(Self::Math(MathBlock { syntax })),
            SyntaxKind::CodeBlock => Some(Self::Code(CodeBlock { syntax })),
            SyntaxKind::Toc => Some(Self::Toc(Toc { syntax })),
            SyntaxKind::Caption => Some(Self::Caption(CaptionBlock { syntax })),
            SyntaxKind::BibliographyBlock => Some(Self::Bibliography(BibliographyBlock { syntax })),
            SyntaxKind::BreakBlock => Some(Self::Break(BreakBlock { syntax })),
            SyntaxKind::ContentControl => {
                Some(Self::ContentControl(BlockContentControl { syntax }))
            }
            SyntaxKind::ProseScope => Some(Self::ProseScope(ProseScope { syntax })),
            SyntaxKind::ProseParagraph => Some(Self::Prose(ProseParagraph { syntax })),
            SyntaxKind::IfBlock => Some(Self::If(IfBlock { syntax })),
            SyntaxKind::ForBlock => Some(Self::For(ForBlock { syntax })),
            SyntaxKind::MatchBlock => Some(Self::Match(MatchBlock { syntax })),
            SyntaxKind::BlockCall => Some(Self::Call(BlockCall { syntax })),
            SyntaxKind::IncludeDirective => Some(Self::Include(IncludeDirective { syntax })),
            SyntaxKind::ChildrenDirective => Some(Self::Children(ChildrenDirective { syntax })),
            _ => None,
        }
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        match self {
            Self::Section(value) => value.origin(),
            Self::HeaderFooter(value) => value.origin(),
            Self::Paragraph(value) => value.origin(),
            Self::Heading(value) => value.origin(),
            Self::List(value) => value.origin(),
            Self::Table(value) => value.origin(),
            Self::Image(value) => value.origin(),
            Self::Textbox(value) => value.origin(),
            Self::Math(value) => value.origin(),
            Self::Code(value) => value.origin(),
            Self::Toc(value) => value.origin(),
            Self::Caption(value) => value.origin(),
            Self::Bibliography(value) => value.origin(),
            Self::Break(value) => value.origin(),
            Self::ContentControl(value) => value.origin(),
            Self::ProseScope(value) => value.origin(),
            Self::Prose(value) => value.origin(),
            Self::If(value) => value.origin(),
            Self::For(value) => value.origin(),
            Self::Match(value) => value.origin(),
            Self::Call(value) => value.origin(),
            Self::Include(value) => value.origin(),
            Self::Children(value) => value.origin(),
        }
    }

    pub(crate) fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::Section(value) => &value.syntax,
            Self::HeaderFooter(value) => &value.syntax,
            Self::Paragraph(value) => &value.syntax,
            Self::Heading(value) => &value.syntax,
            Self::List(value) => &value.syntax,
            Self::Table(value) => &value.syntax,
            Self::Image(value) => &value.syntax,
            Self::Textbox(value) => &value.syntax,
            Self::Math(value) => &value.syntax,
            Self::Code(value) => &value.syntax,
            Self::Toc(value) => &value.syntax,
            Self::Caption(value) => &value.syntax,
            Self::Bibliography(value) => &value.syntax,
            Self::Break(value) => &value.syntax,
            Self::ContentControl(value) => &value.syntax,
            Self::ProseScope(value) => &value.syntax,
            Self::Prose(value) => &value.syntax,
            Self::If(value) => &value.syntax,
            Self::For(value) => &value.syntax,
            Self::Match(value) => &value.syntax,
            Self::Call(value) => &value.syntax,
            Self::Include(value) => &value.syntax,
            Self::Children(value) => &value.syntax,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MatchBlock {
    syntax: SyntaxNode,
}

impl MatchBlock {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::MatchBlock).then_some(Self { syntax })
    }

    pub(crate) fn scrutinee(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    pub(crate) fn arms(&self) -> impl Iterator<Item = MatchArm> + '_ {
        self.syntax.children().filter_map(MatchArm::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct IfBlock {
    syntax: SyntaxNode,
}

impl IfBlock {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::IfBlock).then_some(Self { syntax })
    }

    pub(crate) fn condition(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    pub(crate) fn then_nodes(&self) -> impl Iterator<Item = SyntaxNode> + '_ {
        self.branch_nodes(SyntaxKind::IfBranch)
    }

    pub(crate) fn else_nodes(&self) -> impl Iterator<Item = SyntaxNode> + '_ {
        self.branch_nodes(SyntaxKind::ElseBranch)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }

    fn branch_nodes(&self, kind: SyntaxKind) -> impl Iterator<Item = SyntaxNode> + '_ {
        self.syntax
            .children()
            .find(move |child| child.kind() == kind)
            .into_iter()
            .flat_map(|branch| branch.children())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ForBlock {
    syntax: SyntaxNode,
}

impl ForBlock {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::ForBlock).then_some(Self { syntax })
    }

    pub(crate) fn binding(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn iterable(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    #[cfg(test)]
    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.body_nodes().filter_map(Block::cast)
    }

    pub(crate) fn body_nodes(&self) -> impl Iterator<Item = SyntaxNode> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ForBody)
            .into_iter()
            .flat_map(|body| body.children())
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BlockCall {
    syntax: SyntaxNode,
}

impl BlockCall {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::BlockCall).then_some(Self { syntax })
    }

    pub(crate) fn call(&self) -> Option<CallExpression> {
        self.syntax.children().find_map(CallExpression::cast)
    }

    pub(crate) fn body(&self) -> Option<BlockCallBody> {
        self.syntax.children().find_map(BlockCallBody::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BlockCallBody {
    syntax: SyntaxNode,
}

impl BlockCallBody {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::BlockCallBody).then_some(Self { syntax })
    }

    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.children().filter_map(Block::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct IncludeDirective {
    syntax: SyntaxNode,
}

impl IncludeDirective {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::IncludeDirective).then_some(Self { syntax })
    }

    pub(crate) fn path_token(&self) -> Option<SyntaxToken> {
        if let Some(token) = self
            .syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::StringLiteral)
        {
            return Some(token);
        }
        let arg = self
            .syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)?
            .children()
            .find_map(CallArgument::cast)?;
        if arg.name().is_some() {
            return None;
        }
        let expr = arg.value()?;
        let token = expr.scalar_token()?;
        (!expr.is_negative() && token.kind() == SyntaxKind::StringLiteral).then_some(token)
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ChildrenDirective {
    syntax: SyntaxNode,
}

impl ChildrenDirective {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::ChildrenDirective).then_some(Self { syntax })
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct BlockContentControl {
    syntax: SyntaxNode,
}

impl BlockContentControl {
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

    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.children().filter_map(Block::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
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
        if self.is_markdown() {
            return self
                .syntax
                .children_with_tokens()
                .filter_map(|element| element.into_token())
                .find(|token| token.kind() == SyntaxKind::HeadingMarker);
        }
        self.call_arguments()
            .find(|arg| match arg {
                CallArgument::Positional(_) => true,
                CallArgument::Named(named) => {
                    named.name().is_some_and(|token| token.text() == "level")
                }
            })
            .and_then(|arg| arg.value())
            .and_then(|expr| expr.scalar_token())
    }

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

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ListBlock {
    syntax: SyntaxNode,
}

impl ListBlock {
    pub(crate) fn is_markdown(&self) -> bool {
        !self
            .syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| token.kind() == SyntaxKind::At)
    }

    pub(crate) fn kind_token(&self) -> Option<SyntaxToken> {
        if self.is_markdown() {
            return self.items().next().and_then(ListItem::marker_token);
        }
        self.call_arguments()
            .find(|arg| match arg {
                CallArgument::Positional(_) => true,
                CallArgument::Named(named) => {
                    named.name().is_some_and(|token| token.text() == "kind")
                }
            })
            .and_then(|arg| arg.value())
            .and_then(|value| value.dot_variant())
    }

    pub(crate) fn start_token(&self) -> Option<SyntaxToken> {
        if self.is_markdown() {
            return self.items().next().and_then(ListItem::ordered_start_token);
        }
        self.argument("start")
            .and_then(|argument| argument.value())
            .and_then(|value| value.scalar_token())
    }

    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }

    pub(crate) fn items(&self) -> impl Iterator<Item = ListItem> + '_ {
        self.syntax.children().filter_map(ListItem::cast)
    }

    pub(crate) fn entries(&self) -> impl Iterator<Item = ListEntry> + '_ {
        self.syntax.children().filter_map(ListEntry::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }

    fn argument(&self, name: &str) -> Option<NamedArgument> {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(NamedArgument::cast))
            .find(|argument| argument.name().is_some_and(|token| token.text() == name))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ListEntry {
    Item(ListItem),
    SubList(ListBlock),
    If(IfBlock),
    For(ForBlock),
    Match(MatchBlock),
}

impl ListEntry {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        match syntax.kind() {
            SyntaxKind::ListItem => Some(Self::Item(ListItem { syntax })),
            SyntaxKind::List => Some(Self::SubList(ListBlock { syntax })),
            SyntaxKind::IfBlock => Some(Self::If(IfBlock { syntax })),
            SyntaxKind::ForBlock => Some(Self::For(ForBlock { syntax })),
            SyntaxKind::MatchBlock => Some(Self::Match(MatchBlock { syntax })),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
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

    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.children().filter_map(Block::cast)
    }

    pub(crate) fn is_block_body(&self) -> bool {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| token.kind() == SyntaxKind::LeftBrace)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }

    fn marker_token(self) -> Option<SyntaxToken> {
        for element in self.syntax.children_with_tokens() {
            match element {
                rowan::NodeOrToken::Token(token)
                    if token.kind() == SyntaxKind::UnorderedListMarker =>
                {
                    return Some(token);
                }
                rowan::NodeOrToken::Node(node) if node.kind() == SyntaxKind::OrderedListMarker => {
                    return node
                        .children_with_tokens()
                        .filter_map(|child| child.into_token())
                        .find(|token| token.kind() == SyntaxKind::IntegerLiteral);
                }
                _ => {}
            }
        }
        None
    }

    fn ordered_start_token(self) -> Option<SyntaxToken> {
        self.syntax
            .children()
            .find(|node| node.kind() == SyntaxKind::OrderedListMarker)
            .and_then(|node| {
                node.children_with_tokens()
                    .filter_map(|child| child.into_token())
                    .find(|token| token.kind() == SyntaxKind::IntegerLiteral)
            })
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

    pub(crate) fn items(&self) -> impl Iterator<Item = TableItem> + '_ {
        self.syntax.children().filter_map(TableItem::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TableHeader {
    syntax: SyntaxNode,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TableRow {
    syntax: SyntaxNode,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TableCell {
    syntax: SyntaxNode,
}

impl TableHeader {
    pub(crate) fn arguments(&self) -> impl Iterator<Item = NamedArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(NamedArgument::cast))
    }

    pub(crate) fn items(&self) -> impl Iterator<Item = TableRowItem> + '_ {
        self.syntax.children().filter_map(TableRowItem::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

impl TableRow {
    pub(crate) fn arguments(&self) -> impl Iterator<Item = NamedArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(NamedArgument::cast))
    }

    pub(crate) fn items(&self) -> impl Iterator<Item = TableRowItem> + '_ {
        self.syntax.children().filter_map(TableRowItem::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

impl TableCell {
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum TableItem {
    Header(TableHeader),
    Row(TableRow),
    If(IfBlock),
    For(ForBlock),
    Match(MatchBlock),
}

impl TableItem {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        match syntax.kind() {
            SyntaxKind::TableHeader => Some(Self::Header(TableHeader { syntax })),
            SyntaxKind::TableRow => Some(Self::Row(TableRow { syntax })),
            SyntaxKind::IfBlock => Some(Self::If(IfBlock { syntax })),
            SyntaxKind::ForBlock => Some(Self::For(ForBlock { syntax })),
            SyntaxKind::MatchBlock => Some(Self::Match(MatchBlock { syntax })),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum TableRowItem {
    Cell(TableCell),
    If(IfBlock),
    For(ForBlock),
    Match(MatchBlock),
}

impl TableRowItem {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        match syntax.kind() {
            SyntaxKind::TableCell => Some(Self::Cell(TableCell { syntax })),
            SyntaxKind::IfBlock => Some(Self::If(IfBlock { syntax })),
            SyntaxKind::ForBlock => Some(Self::For(ForBlock { syntax })),
            SyntaxKind::MatchBlock => Some(Self::Match(MatchBlock { syntax })),
            _ => None,
        }
    }
}

pub(crate) struct Image {
    syntax: SyntaxNode,
}

impl Image {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Image).then_some(Self { syntax })
    }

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

pub(crate) struct ProseScope {
    syntax: SyntaxNode,
}

impl ProseScope {
    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }

    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.children().filter_map(Block::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct Textbox {
    syntax: SyntaxNode,
}

impl Textbox {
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

pub(crate) struct Toc {
    syntax: SyntaxNode,
}

impl Toc {
    pub(crate) fn directive_name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .nth(1)
    }

    pub(crate) fn call_arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
            .into_iter()
            .flat_map(|arguments| arguments.children().filter_map(CallArgument::cast))
    }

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

pub(crate) struct CaptionBlock {
    syntax: SyntaxNode,
}

impl CaptionBlock {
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

pub(crate) struct BibliographyBlock {
    syntax: SyntaxNode,
}

impl BibliographyBlock {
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

pub(crate) struct MathBlock {
    syntax: SyntaxNode,
}

impl MathBlock {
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
            .any(|token| {
                matches!(
                    token.kind(),
                    SyntaxKind::LeftBrace | SyntaxKind::DoubleDollar
                )
            })
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct CodeBlock {
    syntax: SyntaxNode,
}

impl CodeBlock {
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
            .find(|token| token.kind() == SyntaxKind::CodeContent)
    }

    pub(crate) fn has_body(&self) -> bool {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| token.kind() == SyntaxKind::LeftBrace)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}
