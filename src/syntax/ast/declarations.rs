use super::*;
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Metadata {
    syntax: SyntaxNode,
}
impl Metadata {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
