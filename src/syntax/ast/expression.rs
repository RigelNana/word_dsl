use super::*;
pub(crate) struct NamedArgument {
    syntax: SyntaxNode,
}
impl NamedArgument {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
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
