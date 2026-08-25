mod ast;
mod lexer;
mod parser;
#[cfg(test)]
mod tests;

use rowan::{GreenNode, Language, SyntaxKind as RawSyntaxKind};

pub(crate) use ast::{
    Block, Document, Expression, FieldInterpolation, Heading, Image, Inline, InlineSequence,
    ListBlock, Metadata, Paragraph, ProseParagraph, Section, Style, Table, Theme, Toc,
};
use lexer::Lexer;
use parser::Parser;

pub(crate) type SyntaxNode = rowan::SyntaxNode<WordLanguage>;
pub(crate) type SyntaxToken = rowan::SyntaxToken<WordLanguage>;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) enum WordLanguage {}

impl Language for WordLanguage {
    type Kind = SyntaxKind;

    fn kind_from_raw(raw: RawSyntaxKind) -> Self::Kind {
        match raw.0 {
            0 => SyntaxKind::Root,
            1 => SyntaxKind::Document,
            2 => SyntaxKind::Paragraph,
            3 => SyntaxKind::DocumentKeyword,
            4 => SyntaxKind::ParagraphKeyword,
            5 => SyntaxKind::LeftBrace,
            6 => SyntaxKind::RightBrace,
            7 => SyntaxKind::LeftBracket,
            8 => SyntaxKind::RightBracket,
            9 => SyntaxKind::Identifier,
            10 => SyntaxKind::Text,
            11 => SyntaxKind::Whitespace,
            12 => SyntaxKind::Newline,
            13 => SyntaxKind::LineComment,
            14 => SyntaxKind::ErrorToken,
            15 => SyntaxKind::ProseParagraph,
            16 => SyntaxKind::ProseLine,
            17 => SyntaxKind::EscapedProseLine,
            18 => SyntaxKind::Escape,
            19 => SyntaxKind::ProseText,
            20 => SyntaxKind::InlineSequence,
            21 => SyntaxKind::InlineText,
            22 => SyntaxKind::Strong,
            23 => SyntaxKind::Emphasis,
            24 => SyntaxKind::Asterisk,
            25 => SyntaxKind::Heading,
            26 => SyntaxKind::ArgumentList,
            27 => SyntaxKind::NamedArgument,
            28 => SyntaxKind::HeadingKeyword,
            29 => SyntaxKind::HeadingMarker,
            30 => SyntaxKind::LeftParen,
            31 => SyntaxKind::RightParen,
            32 => SyntaxKind::Colon,
            33 => SyntaxKind::Comma,
            34 => SyntaxKind::IntegerLiteral,
            35 => SyntaxKind::List,
            36 => SyntaxKind::ListItem,
            37 => SyntaxKind::OrderedListMarker,
            38 => SyntaxKind::ListKeyword,
            39 => SyntaxKind::ItemKeyword,
            40 => SyntaxKind::UnorderedListMarker,
            41 => SyntaxKind::Dot,
            42 => SyntaxKind::Table,
            43 => SyntaxKind::TableKeyword,
            44 => SyntaxKind::Expression,
            45 => SyntaxKind::ListExpression,
            46 => SyntaxKind::StringLiteral,
            47 => SyntaxKind::LengthLiteral,
            48 => SyntaxKind::DecimalLiteral,
            49 => SyntaxKind::Minus,
            50 => SyntaxKind::Image,
            51 => SyntaxKind::ImageKeyword,
            52 => SyntaxKind::RecordExpression,
            53 => SyntaxKind::Toc,
            54 => SyntaxKind::FieldInterpolation,
            55 => SyntaxKind::FieldCall,
            56 => SyntaxKind::InterpolationStart,
            57 => SyntaxKind::InterpolationEnd,
            58 => SyntaxKind::RangeInclusive,
            59 => SyntaxKind::IntegerRangeExpression,
            60 => SyntaxKind::Metadata,
            61 => SyntaxKind::MetadataKeyword,
            62 => SyntaxKind::MetadataProperty,
            63 => SyntaxKind::Section,
            64 => SyntaxKind::SectionKeyword,
            65 => SyntaxKind::Theme,
            66 => SyntaxKind::ThemeKeyword,
            67 => SyntaxKind::ThemeProperty,
            68 => SyntaxKind::Style,
            69 => SyntaxKind::StyleKeyword,
            70 => SyntaxKind::StyleProperty,
            71 => SyntaxKind::QualifiedNameExpression,
            72 => SyntaxKind::ColorLiteral,
            73 => SyntaxKind::Underscore,
            74 => SyntaxKind::Caret,
            75 => SyntaxKind::Tilde,
            76 => SyntaxKind::Underline,
            77 => SyntaxKind::Superscript,
            78 => SyntaxKind::Subscript,
            79 => SyntaxKind::Strikethrough,
            _ => unreachable!("green trees contain only Word DSL syntax kinds"),
        }
    }

    fn kind_to_raw(kind: Self::Kind) -> RawSyntaxKind {
        RawSyntaxKind(kind as u16)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[repr(u16)]
pub(crate) enum SyntaxKind {
    Root,
    Document,
    Paragraph,
    DocumentKeyword,
    ParagraphKeyword,
    LeftBrace,
    RightBrace,
    LeftBracket,
    RightBracket,
    Identifier,
    Text,
    Whitespace,
    Newline,
    LineComment,
    ErrorToken,
    ProseParagraph,
    ProseLine,
    EscapedProseLine,
    Escape,
    ProseText,
    InlineSequence,
    InlineText,
    Strong,
    Emphasis,
    Asterisk,
    Heading,
    ArgumentList,
    NamedArgument,
    HeadingKeyword,
    HeadingMarker,
    LeftParen,
    RightParen,
    Colon,
    Comma,
    IntegerLiteral,
    List,
    ListItem,
    OrderedListMarker,
    ListKeyword,
    ItemKeyword,
    UnorderedListMarker,
    Dot,
    Table,
    TableKeyword,
    Expression,
    ListExpression,
    StringLiteral,
    LengthLiteral,
    DecimalLiteral,
    Minus,
    Image,
    ImageKeyword,
    RecordExpression,
    Toc,
    FieldInterpolation,
    FieldCall,
    InterpolationStart,
    InterpolationEnd,
    RangeInclusive,
    IntegerRangeExpression,
    Metadata,
    MetadataKeyword,
    MetadataProperty,
    Section,
    SectionKeyword,
    Theme,
    ThemeKeyword,
    ThemeProperty,
    Style,
    StyleKeyword,
    StyleProperty,
    QualifiedNameExpression,
    ColorLiteral,
    Underscore,
    Caret,
    Tilde,
    Underline,
    Superscript,
    Subscript,
    Strikethrough,
}

impl SyntaxKind {
    pub(crate) const fn description(self) -> &'static str {
        match self {
            Self::Root => "source file",
            Self::Document => "document",
            Self::Paragraph => "paragraph",
            Self::DocumentKeyword => "`document`",
            Self::ParagraphKeyword => "`paragraph`",
            Self::LeftBrace => "`{`",
            Self::RightBrace => "`}`",
            Self::LeftBracket => "`[`",
            Self::RightBracket => "`]`",
            Self::Identifier => "identifier",
            Self::Text => "paragraph text",
            Self::Whitespace => "whitespace",
            Self::Newline => "newline",
            Self::LineComment => "line comment",
            Self::ErrorToken => "unrecognized character",
            Self::ProseParagraph => "prose paragraph",
            Self::ProseLine => "prose line",
            Self::EscapedProseLine => "escaped prose line",
            Self::Escape => "prose escape",
            Self::ProseText => "prose text",
            Self::InlineSequence => "inline content",
            Self::InlineText => "inline text",
            Self::Strong => "strong inline content",
            Self::Emphasis => "emphasized inline content",
            Self::Asterisk => "`*`",
            Self::Heading => "heading",
            Self::ArgumentList => "argument list",
            Self::NamedArgument => "named argument",
            Self::HeadingKeyword => "`heading`",
            Self::HeadingMarker => "heading marker",
            Self::LeftParen => "`(`",
            Self::RightParen => "`)`",
            Self::Colon => "`:`",
            Self::Comma => "`,`",
            Self::IntegerLiteral => "integer literal",
            Self::List => "list",
            Self::ListItem => "list item",
            Self::OrderedListMarker => "ordered list marker",
            Self::ListKeyword => "`list`",
            Self::ItemKeyword => "`item`",
            Self::UnorderedListMarker => "`-`",
            Self::Dot => "`.`",
            Self::Table => "table",
            Self::TableKeyword => "`table`",
            Self::Expression => "expression",
            Self::ListExpression => "list expression",
            Self::StringLiteral => "string literal",
            Self::LengthLiteral => "length literal",
            Self::DecimalLiteral => "decimal literal",
            Self::Minus => "`-`",
            Self::Image => "image",
            Self::ImageKeyword => "`image`",
            Self::RecordExpression => "record expression",
            Self::Toc => "table of contents",
            Self::FieldInterpolation => "field interpolation",
            Self::FieldCall => "field call",
            Self::InterpolationStart => "`{{`",
            Self::InterpolationEnd => "`}}`",
            Self::RangeInclusive => "`..=`",
            Self::IntegerRangeExpression => "inclusive integer range",
            Self::Metadata => "metadata declaration",
            Self::MetadataKeyword => "`metadata`",
            Self::MetadataProperty => "metadata property",
            Self::Section => "section",
            Self::SectionKeyword => "`section`",
            Self::Theme => "theme declaration",
            Self::ThemeKeyword => "`theme`",
            Self::ThemeProperty => "theme property",
            Self::Style => "style declaration",
            Self::StyleKeyword => "`style`",
            Self::StyleProperty => "style property",
            Self::QualifiedNameExpression => "qualified name",
            Self::ColorLiteral => "color literal",
            Self::Underscore => "`_`",
            Self::Caret => "`^`",
            Self::Tilde => "`~`",
            Self::Underline => "underlined inline content",
            Self::Superscript => "superscript inline content",
            Self::Subscript => "subscript inline content",
            Self::Strikethrough => "struck inline content",
        }
    }
}

pub(crate) struct Parse {
    green: GreenNode,
    diagnostics: Vec<crate::Diagnostic>,
}

impl Parse {
    pub(crate) fn new(source: &str) -> Self {
        let tokens = Lexer::new(source).lex();
        let parsed = Parser::new(source, &tokens).parse();
        Self {
            green: parsed.green,
            diagnostics: parsed.diagnostics,
        }
    }

    pub(crate) fn syntax(&self) -> SyntaxNode {
        SyntaxNode::new_root(self.green.clone())
    }

    pub(crate) fn metadata(&self) -> impl Iterator<Item = Metadata> {
        self.syntax().children().filter_map(Metadata::cast)
    }
    pub(crate) fn themes(&self) -> impl Iterator<Item = Theme> {
        self.syntax().children().filter_map(Theme::cast)
    }

    pub(crate) fn styles(&self) -> impl Iterator<Item = Style> {
        self.syntax().children().filter_map(Style::cast)
    }

    pub(crate) fn document(&self) -> Option<Document> {
        Document::cast(
            self.syntax()
                .children()
                .find(|node| node.kind() == SyntaxKind::Document)?,
        )
    }

    pub(crate) fn diagnostics(&self) -> &[crate::Diagnostic] {
        &self.diagnostics
    }

    pub(crate) fn into_diagnostics(self) -> Vec<crate::Diagnostic> {
        self.diagnostics
    }
}
