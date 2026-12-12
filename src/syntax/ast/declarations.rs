use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Import {
    syntax: SyntaxNode,
}

impl Import {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Import).then_some(Self { syntax })
    }

    pub(crate) fn path_token(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::StringLiteral)
    }

    pub(crate) fn alias_token(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .skip_while(|token| token.kind() != SyntaxKind::StringLiteral)
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .nth(1)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Preset {
    syntax: SyntaxNode,
}

impl Preset {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Preset).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .take_while(|token| token.kind() != SyntaxKind::Colon)
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .nth(1)
    }

    pub(crate) fn kind_token(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .skip_while(|token| token.kind() != SyntaxKind::Colon)
            .skip(1)
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn properties(&self) -> impl Iterator<Item = PresetProperty> + '_ {
        self.syntax.children().filter_map(PresetProperty::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct PresetProperty {
    syntax: SyntaxNode,
}

impl PresetProperty {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::PresetProperty).then_some(Self { syntax })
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
pub(crate) struct BibliographyDecl {
    syntax: SyntaxNode,
}

impl BibliographyDecl {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Bibliography).then_some(Self { syntax })
    }

    pub(crate) fn path_token(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::StringLiteral)
    }

    pub(crate) fn properties(&self) -> impl Iterator<Item = BibliographyProperty> + '_ {
        self.syntax
            .children()
            .filter_map(BibliographyProperty::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct BibliographyProperty {
    syntax: SyntaxNode,
}

impl BibliographyProperty {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::BibliographyProperty).then_some(Self { syntax })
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
pub(crate) struct Settings {
    syntax: SyntaxNode,
}

impl Settings {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Settings).then_some(Self { syntax })
    }

    pub(crate) fn properties(&self) -> impl Iterator<Item = SettingsProperty> + '_ {
        self.syntax.children().filter_map(SettingsProperty::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct SettingsProperty {
    syntax: SyntaxNode,
}

impl SettingsProperty {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::SettingsProperty).then_some(Self { syntax })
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
        if self.qualified_name_node().is_some() {
            return None;
        }
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .take_while(|token| token.kind() != SyntaxKind::Colon)
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .nth(1)
    }

    pub(crate) fn qualified_name_node(&self) -> Option<SyntaxNode> {
        self.syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::QualifiedNameExpression)
    }

    pub(crate) fn qualified_name(&self) -> Option<(String, SourceSpan)> {
        let node = self.qualified_name_node()?;
        let parts: Vec<String> = node
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .map(|token| token.text().to_owned())
            .collect();
        (!parts.is_empty()).then(|| (parts.join("."), SourceSpan::from_range(node.text_range())))
    }

    pub(crate) fn kind_token(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .skip_while(|token| token.kind() != SyntaxKind::Colon)
            .skip(1)
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn properties(&self) -> impl Iterator<Item = StyleProperty> + '_ {
        self.syntax.children().filter_map(StyleProperty::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DataStore {
    syntax: SyntaxNode,
}

impl DataStore {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::DataStore).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .nth(1)
    }

    pub(crate) fn properties(&self) -> impl Iterator<Item = DataStoreProperty> + '_ {
        self.syntax.children().filter_map(DataStoreProperty::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct DataStoreProperty {
    syntax: SyntaxNode,
}

impl DataStoreProperty {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::DataStoreProperty).then_some(Self { syntax })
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
pub(crate) struct Numbering {
    syntax: SyntaxNode,
}

impl Numbering {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Numbering).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .nth(1)
    }

    pub(crate) fn properties(&self) -> impl Iterator<Item = NumberingProperty> + '_ {
        self.syntax.children().filter_map(NumberingProperty::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

pub(crate) struct NumberingProperty {
    syntax: SyntaxNode,
}

impl NumberingProperty {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::NumberingProperty).then_some(Self { syntax })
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
pub(crate) struct Params {
    syntax: SyntaxNode,
}

impl Params {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::Params).then_some(Self { syntax })
    }

    pub(crate) fn properties(&self) -> impl Iterator<Item = ParamProperty> + '_ {
        self.syntax.children().filter_map(ParamProperty::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ParamProperty {
    syntax: SyntaxNode,
}

impl ParamProperty {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::ParamProperty).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.identifiers().next()
    }

    pub(crate) fn param_type(&self) -> Option<ParamType> {
        self.syntax.children().find_map(ParamType::cast)
    }

    pub(crate) fn default_value(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ParamType {
    syntax: SyntaxNode,
}

impl ParamType {
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::TypeExpression).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        if self.qualified_name().is_some() {
            return None;
        }
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn qualified_name(&self) -> Option<Vec<SyntaxToken>> {
        let node = self
            .syntax
            .children()
            .find(|child| child.kind() == SyntaxKind::QualifiedNameExpression)?;
        let parts: Vec<_> = node
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .collect();
        (!parts.is_empty()).then_some(parts)
    }

    pub(crate) fn item_type(&self) -> Option<Self> {
        self.syntax.children().find_map(Self::cast)
    }

    pub(crate) fn fields(&self) -> impl Iterator<Item = (SyntaxToken, Self)> + '_ {
        self.syntax
            .children()
            .filter(|child| child.kind() == SyntaxKind::TypeField)
            .filter_map(|field| {
                let name = field
                    .children_with_tokens()
                    .filter_map(|element| element.into_token())
                    .find(|token| token.kind() == SyntaxKind::Identifier)?;
                let field_type = field.children().find_map(Self::cast)?;
                Some((name, field_type))
            })
    }

    pub(crate) fn is_record(&self) -> bool {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| token.kind() == SyntaxKind::LeftBrace)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EnumDeclaration {
    syntax: SyntaxNode,
}

impl EnumDeclaration {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::EnumDeclaration).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .nth(1)
    }

    pub(crate) fn variants(&self) -> impl Iterator<Item = SyntaxToken> + '_ {
        self.syntax
            .children()
            .filter(|child| child.kind() == SyntaxKind::EnumVariant)
            .filter_map(|variant| {
                variant
                    .children_with_tokens()
                    .filter_map(|element| element.into_token())
                    .find(|token| token.kind() == SyntaxKind::Identifier)
            })
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LetDeclaration {
    syntax: SyntaxNode,
}

impl LetDeclaration {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::LetDeclaration).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .nth(1)
    }

    pub(crate) fn value(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CallableParameter {
    syntax: SyntaxNode,
}

impl CallableParameter {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::CallableParameter).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == SyntaxKind::Identifier)
    }

    pub(crate) fn param_type(&self) -> Option<ParamType> {
        self.syntax.children().find_map(ParamType::cast)
    }

    pub(crate) fn default_value(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FunctionDeclaration {
    syntax: SyntaxNode,
}

impl FunctionDeclaration {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::FunctionDeclaration).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .nth(1)
    }

    pub(crate) fn parameters(&self) -> impl Iterator<Item = CallableParameter> + '_ {
        self.syntax.children().filter_map(CallableParameter::cast)
    }

    pub(crate) fn return_type(&self) -> Option<ParamType> {
        self.syntax.children().find_map(ParamType::cast)
    }

    pub(crate) fn body(&self) -> Option<Expression> {
        self.syntax.children().find_map(Expression::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ComponentKind {
    Blocks,
    Inline,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ComponentDeclaration {
    syntax: SyntaxNode,
}

impl ComponentDeclaration {
    pub(crate) fn cast(syntax: SyntaxNode) -> Option<Self> {
        (syntax.kind() == SyntaxKind::ComponentDeclaration).then_some(Self { syntax })
    }

    pub(crate) fn name(&self) -> Option<SyntaxToken> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .nth(1)
    }

    pub(crate) fn parameters(&self) -> impl Iterator<Item = CallableParameter> + '_ {
        self.syntax.children().filter_map(CallableParameter::cast)
    }

    pub(crate) fn kind(&self) -> Option<ComponentKind> {
        self.syntax
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .find_map(|token| match token.kind() {
                SyntaxKind::BlocksKeyword => Some(ComponentKind::Blocks),
                SyntaxKind::InlineKeyword => Some(ComponentKind::Inline),
                _ => None,
            })
    }

    pub(crate) fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.children().filter_map(Block::cast)
    }

    pub(crate) fn inline_body(&self) -> Option<InlineSequence> {
        self.syntax.children().find_map(InlineSequence::cast)
    }

    pub(crate) fn origin(&self) -> SourceSpan {
        SourceSpan::from_range(self.syntax.text_range())
    }
}
