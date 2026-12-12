use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PositionalArgument {
    syntax: SyntaxNode,
}

impl PositionalArgument {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::PositionalArgument).then_some(Self { syntax })
    }

    pub(crate) fn value(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CallArgument {
    Positional(PositionalArgument),
    Named(NamedArgument),
}

impl CallArgument {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        if let Some(argument) = PositionalArgument::cast(syntax.clone()) {
            Some(Self::Positional(argument))
        } else {
            NamedArgument::cast(syntax).map(Self::Named)
        }
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        match self {
            Self::Positional(_) => None,
            Self::Named(argument) => argument.name(),
        }
    }

    pub(crate) fn value(&self) -> Option<Expression> {
        match self {
            Self::Positional(argument) => argument.value(),
            Self::Named(argument) => argument.value(),
        }
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        match self {
            Self::Positional(argument) => argument.origin(),
            Self::Named(argument) => argument.origin(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CallExpression {
    syntax: SyntaxNode,
}

impl CallExpression {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::CallExpression).then_some(Self { syntax })
    }

    pub(crate) fn callee(&self) -> Option<SyntaxToken> {
        if self.qualified_callee().is_some() {
            return None;
        }
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn qualified_callee(&self) -> Option<(Vec<String>, SourceSpan)> {
        let node = self
            .syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::QualifiedNameExpression)?;
        let parts: Vec<String> = node
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .map(|token| token.text().to_owned())
            .collect();
        (!parts.is_empty()).then(|| (parts, SourceSpan::from_range(node.text_range())))
    }

    pub(crate) fn callee_display(&self) -> Option<(String, SourceSpan)> {
        if let Some((parts, span)) = self.qualified_callee() {
            return Some((parts.join("."), span));
        }
        self.callee().map(|token| {
            (
                token.text().to_owned(),
                SourceSpan::from_range(token.text_range()),
            )
        })
    }

    pub(crate) fn arguments(&self) -> impl Iterator<Item = CallArgument> + '_ {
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
pub(crate) struct IfExpression {
    syntax: SyntaxNode,
}

impl IfExpression {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::IfExpression).then_some(Self { syntax })
    }

    pub(crate) fn expressions(&self) -> impl Iterator<Item = Expression> + '_ {
        self.syntax.children().filter_map(Expression::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MatchPattern {
    syntax: SyntaxNode,
}

impl MatchPattern {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::MatchPattern).then_some(Self { syntax })
    }

    pub(crate) fn dot_variant(&self) -> Option<SyntaxToken> {
        let mut tokens = self
            .syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| {
                !matches!(
                    token.kind(),
                    SyntaxKind::Whitespace | SyntaxKind::Newline | SyntaxKind::LineComment
                )
            });
        let first = tokens.next()?;
        if first.kind() != SyntaxKind::Dot {
            return None;
        }
        tokens.next()
    }

    pub(crate) fn qualified_segments(&self) -> Option<Vec<SyntaxToken>> {
        let tokens: Vec<_> = self
            .syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| {
                !matches!(
                    token.kind(),
                    SyntaxKind::Whitespace | SyntaxKind::Newline | SyntaxKind::LineComment
                )
            })
            .collect();
        if tokens.len() < 3 || tokens.len() % 2 == 0 || tokens[0].kind() != SyntaxKind::Identifier {
            return None;
        }
        let mut segments = Vec::with_capacity(tokens.len().div_ceil(2));
        for (index, token) in tokens.into_iter().enumerate() {
            if index % 2 == 1 {
                if token.kind() != SyntaxKind::Dot {
                    return None;
                }
            } else {
                segments.push(token);
            }
        }
        Some(segments)
    }

    pub(crate) fn identifiers(&self) -> Vec<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .collect()
    }

    pub(crate) fn token(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| {
                matches!(
                    token.kind(),
                    SyntaxKind::Identifier
                        | SyntaxKind::NoneKeyword
                        | SyntaxKind::Underscore
                        | SyntaxKind::Dot
                )
            })
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MatchArm {
    syntax: SyntaxNode,
}

impl MatchArm {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::MatchArm).then_some(Self { syntax })
    }

    pub(crate) fn pattern(&self) -> Option<MatchPattern> {
        self.syntax.children().find_map(MatchPattern::cast)
    }

    pub(crate) fn value(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    pub(crate) fn body_nodes(&self) -> impl Iterator<Item = SyntaxNode> + '_ {
        self.syntax.children().filter(|child| {
            !matches!(
                child.kind(),
                SyntaxKind::MatchPattern | SyntaxKind::Expression
            )
        })
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MatchExpression {
    syntax: SyntaxNode,
}

impl MatchExpression {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::MatchExpression).then_some(Self { syntax })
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
                        | SyntaxKind::NoneKeyword
                )
            })
    }

    fn sole_child(&self, kind: SyntaxKind) -> Option<SyntaxNode> {
        let mut elements = self.syntax.children_with_tokens().filter(|element| {
            !matches!(
                element.kind(),
                SyntaxKind::Whitespace | SyntaxKind::Newline | SyntaxKind::LineComment
            )
        });
        let only = elements.next()?.into_node()?;
        (only.kind() == kind && elements.next().is_none()).then_some(only)
    }

    pub(crate) fn dot_variant(&self) -> Option<SyntaxToken> {
        let variant = self.sole_child(SyntaxKind::DotVariantExpression)?;
        variant
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| {
                !matches!(
                    token.kind(),
                    SyntaxKind::Dot
                        | SyntaxKind::Whitespace
                        | SyntaxKind::Newline
                        | SyntaxKind::LineComment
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
        self.sole_child(SyntaxKind::ListExpression)
            .and_then(ListExpression::cast)
    }

    pub(crate) fn record(&self) -> Option<RecordExpression> {
        self.sole_child(SyntaxKind::RecordExpression)
            .and_then(RecordExpression::cast)
    }

    pub(crate) fn qualified_name(&self) -> Option<Vec<SyntaxToken>> {
        let expression = self.sole_child(SyntaxKind::QualifiedNameExpression)?;
        Some(
            expression
                .children_with_tokens()
                .filter_map(|element| element.into_token())
                .filter(|token| token.kind() == SyntaxKind::Identifier)
                .collect(),
        )
    }

    pub(crate) fn integer_range(&self) -> Option<IntegerRangeExpression> {
        self.sole_child(SyntaxKind::IntegerRangeExpression)
            .and_then(IntegerRangeExpression::cast)
    }

    pub(crate) fn call(&self) -> Option<CallExpression> {
        self.sole_child(SyntaxKind::CallExpression)
            .and_then(CallExpression::cast)
    }

    pub(crate) fn if_expression(&self) -> Option<IfExpression> {
        self.sole_child(SyntaxKind::IfExpression)
            .and_then(IfExpression::cast)
    }

    pub(crate) fn match_expression(&self) -> Option<MatchExpression> {
        self.sole_child(SyntaxKind::MatchExpression)
            .and_then(MatchExpression::cast)
    }

    pub(crate) fn calls(&self) -> impl Iterator<Item = CallExpression> + '_ {
        self.syntax.descendants().filter_map(CallExpression::cast)
    }

    pub(crate) fn tokens(&self) -> impl Iterator<Item = SyntaxToken> + '_ {
        self.syntax
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| {
                !matches!(
                    token.kind(),
                    SyntaxKind::Whitespace | SyntaxKind::Newline | SyntaxKind::LineComment
                )
            })
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ListComprehension {
    syntax: SyntaxNode,
}

impl ListComprehension {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::ListComprehensionExpression).then_some(Self { syntax })
    }

    pub(crate) fn binding(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn element(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    pub(crate) fn iterable(&self) -> Option<Expression> {
        self.syntax.children().filter_map(Expression::cast).nth(1)
    }

    pub(crate) fn filter(&self) -> Option<Expression> {
        self.syntax.children().filter_map(Expression::cast).nth(2)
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

    pub(crate) fn comprehension(&self) -> Option<ListComprehension> {
        self.syntax.children().find_map(ListComprehension::cast)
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
