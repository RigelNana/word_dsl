mod ast;
mod lexer;
mod parser;
#[cfg(test)]
mod tests;

use rowan::{GreenNode, Language, SyntaxKind as RawSyntaxKind};

pub(crate) use ast::{
    BibliographyBlock, BibliographyDecl, Block, BlockCall, BlockContentControl, Bookmark,
    BreakBlock, CallArgument, CallExpression, CallableParameter, CaptionBlock, ChildrenDirective,
    CiteInline, CodeBlock, Comment, ComponentDeclaration, ComponentKind, DataStore, Document,
    EnumDeclaration, Expression, FieldCall, FieldInterpolation, ForBlock, FunctionDeclaration,
    HeaderFooter, Heading, IfBlock, Image, Import, IncludeDirective, Inline, InlineBreak,
    InlineContentControl, InlineMath, InlineSequence, InlineSymbol, InlineTab, LetDeclaration,
    Link, ListBlock, ListComprehension, ListEntry, ListItem, MatchArm, MatchBlock, MatchPattern,
    MathBlock, Metadata, NamedArgument, Note, Numbering, Paragraph, ParamType, Params, Preset,
    ProseParagraph, ProseScope, RecordExpression, Revision, Section, Settings, Span, Style, Table,
    TableCell, TableItem, TableRowItem, Textbox, Theme, Toc, ValueInterpolation,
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
        SyntaxKind::from_raw(raw.0)
    }

    fn kind_to_raw(kind: Self::Kind) -> RawSyntaxKind {
        RawSyntaxKind(kind as u16)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[repr(u16)]
pub(crate) enum SyntaxKind {
    // Structural nodes
    Root = 0,
    Preamble = 1,
    Document = 2,
    Section = 3,
    Header = 4,
    Footer = 5,
    Paragraph = 6,
    ProseParagraph = 7,
    ProseLine = 8,
    EscapedProseLine = 9,
    Heading = 10,
    List = 11,
    ListItem = 12,
    OrderedListMarker = 13,
    Table = 14,
    TableHeader = 15,
    TableRow = 16,
    TableCell = 17,
    Image = 18,
    Textbox = 19,
    Toc = 20,
    ContentControl = 21,
    IfBlock = 22,
    IfBranch = 23,
    ElseBranch = 24,
    ForBlock = 25,
    ForBody = 26,
    MatchBlock = 27,
    MatchArm = 28,
    MatchPattern = 29,
    BlockCall = 30,

    // Inline nodes
    InlineSequence = 31,
    InlineText = 32,
    Strong = 33,
    Emphasis = 34,
    Underline = 35,
    Superscript = 36,
    Subscript = 37,
    Strikethrough = 38,
    Span = 39,
    Bookmark = 40,
    Comment = 41,
    Revision = 42,
    Note = 43,
    FieldInterpolation = 44,
    FieldCall = 45,
    ValueInterpolation = 46,

    // Declaration nodes
    Metadata = 47,
    MetadataProperty = 48,
    Theme = 49,
    ThemeProperty = 50,
    Style = 51,
    StyleProperty = 52,
    DataStore = 53,
    DataStoreProperty = 54,
    Params = 55,
    ParamProperty = 56,
    EnumDeclaration = 57,
    EnumVariant = 58,
    LetDeclaration = 59,
    FunctionDeclaration = 60,
    ComponentDeclaration = 61,
    CallableParameter = 62,
    TypeExpression = 63,
    TypeField = 64,

    // Expression nodes
    ArgumentList = 65,
    NamedArgument = 66,
    PositionalArgument = 67,
    Expression = 68,
    ListExpression = 69,
    ListComprehensionExpression = 70,
    RecordExpression = 71,
    QualifiedNameExpression = 72,
    DotVariantExpression = 73,
    IntegerRangeExpression = 74,
    CallExpression = 75,
    IfExpression = 76,
    MatchExpression = 77,

    // Tokens
    PreambleFence = 78,
    At = 79,
    LeftBrace = 80,
    RightBrace = 81,
    LeftBracket = 82,
    RightBracket = 83,
    LeftParen = 84,
    RightParen = 85,
    Colon = 86,
    Comma = 87,
    Dot = 88,
    OptionalDot = 89,
    RangeInclusive = 90,
    Arrow = 91,
    FatArrow = 92,
    Equals = 93,
    EqEq = 94,
    NotEq = 95,
    Bang = 96,
    Plus = 97,
    Minus = 98,
    Asterisk = 99,
    AmpAmp = 100,
    PipePipe = 101,
    Less = 102,
    LessEq = 103,
    Greater = 104,
    GreaterEq = 105,
    Coalesce = 106,
    Underscore = 107,
    Caret = 108,
    Tilde = 109,
    IfKeyword = 110,
    ElseKeyword = 111,
    ForKeyword = 112,
    InKeyword = 113,
    MatchKeyword = 114,
    NoneKeyword = 115,
    BlocksKeyword = 116,
    InlineKeyword = 117,
    Identifier = 118,
    IntegerLiteral = 119,
    DecimalLiteral = 120,
    LengthLiteral = 121,
    StringLiteral = 122,
    ColorLiteral = 123,
    HeadingMarker = 124,
    UnorderedListMarker = 125,
    Escape = 126,
    Text = 127,
    ProseText = 128,
    Whitespace = 129,
    Newline = 130,
    LineComment = 131,
    ErrorToken = 132,
    BreakBlock = 133,
    InlineBreak = 134,
    InlineTab = 135,
    Link = 136,
    Numbering = 137,
    NumberingProperty = 138,
    Settings = 139,
    SettingsProperty = 140,
    InlineSymbol = 141,
    MathBlock = 142,
    InlineMath = 143,
    Dollar = 144,
    DoubleDollar = 145,
    MathContent = 146,
    Import = 147,
    Preset = 148,
    PresetProperty = 149,
    IncludeDirective = 150,
    ChildrenDirective = 151,
    BlockCallBody = 152,
    Bibliography = 153,
    BibliographyProperty = 154,
    Caption = 155,
    BibliographyBlock = 156,
    Cite = 157,
    ProseScope = 158,
    CodeBlock = 159,
    CodeContent = 160,
}

impl SyntaxKind {
    fn from_raw(raw: u16) -> Self {
        match raw {
            0 => Self::Root,
            1 => Self::Preamble,
            2 => Self::Document,
            3 => Self::Section,
            4 => Self::Header,
            5 => Self::Footer,
            6 => Self::Paragraph,
            7 => Self::ProseParagraph,
            8 => Self::ProseLine,
            9 => Self::EscapedProseLine,
            10 => Self::Heading,
            11 => Self::List,
            12 => Self::ListItem,
            13 => Self::OrderedListMarker,
            14 => Self::Table,
            15 => Self::TableHeader,
            16 => Self::TableRow,
            17 => Self::TableCell,
            18 => Self::Image,
            19 => Self::Textbox,
            20 => Self::Toc,
            21 => Self::ContentControl,
            22 => Self::IfBlock,
            23 => Self::IfBranch,
            24 => Self::ElseBranch,
            25 => Self::ForBlock,
            26 => Self::ForBody,
            27 => Self::MatchBlock,
            28 => Self::MatchArm,
            29 => Self::MatchPattern,
            30 => Self::BlockCall,
            31 => Self::InlineSequence,
            32 => Self::InlineText,
            33 => Self::Strong,
            34 => Self::Emphasis,
            35 => Self::Underline,
            36 => Self::Superscript,
            37 => Self::Subscript,
            38 => Self::Strikethrough,
            39 => Self::Span,
            40 => Self::Bookmark,
            41 => Self::Comment,
            42 => Self::Revision,
            43 => Self::Note,
            44 => Self::FieldInterpolation,
            45 => Self::FieldCall,
            46 => Self::ValueInterpolation,
            47 => Self::Metadata,
            48 => Self::MetadataProperty,
            49 => Self::Theme,
            50 => Self::ThemeProperty,
            51 => Self::Style,
            52 => Self::StyleProperty,
            53 => Self::DataStore,
            54 => Self::DataStoreProperty,
            55 => Self::Params,
            56 => Self::ParamProperty,
            57 => Self::EnumDeclaration,
            58 => Self::EnumVariant,
            59 => Self::LetDeclaration,
            60 => Self::FunctionDeclaration,
            61 => Self::ComponentDeclaration,
            62 => Self::CallableParameter,
            63 => Self::TypeExpression,
            64 => Self::TypeField,
            65 => Self::ArgumentList,
            66 => Self::NamedArgument,
            67 => Self::PositionalArgument,
            68 => Self::Expression,
            69 => Self::ListExpression,
            70 => Self::ListComprehensionExpression,
            71 => Self::RecordExpression,
            72 => Self::QualifiedNameExpression,
            73 => Self::DotVariantExpression,
            74 => Self::IntegerRangeExpression,
            75 => Self::CallExpression,
            76 => Self::IfExpression,
            77 => Self::MatchExpression,
            78 => Self::PreambleFence,
            79 => Self::At,
            80 => Self::LeftBrace,
            81 => Self::RightBrace,
            82 => Self::LeftBracket,
            83 => Self::RightBracket,
            84 => Self::LeftParen,
            85 => Self::RightParen,
            86 => Self::Colon,
            87 => Self::Comma,
            88 => Self::Dot,
            89 => Self::OptionalDot,
            90 => Self::RangeInclusive,
            91 => Self::Arrow,
            92 => Self::FatArrow,
            93 => Self::Equals,
            94 => Self::EqEq,
            95 => Self::NotEq,
            96 => Self::Bang,
            97 => Self::Plus,
            98 => Self::Minus,
            99 => Self::Asterisk,
            100 => Self::AmpAmp,
            101 => Self::PipePipe,
            102 => Self::Less,
            103 => Self::LessEq,
            104 => Self::Greater,
            105 => Self::GreaterEq,
            106 => Self::Coalesce,
            107 => Self::Underscore,
            108 => Self::Caret,
            109 => Self::Tilde,
            110 => Self::IfKeyword,
            111 => Self::ElseKeyword,
            112 => Self::ForKeyword,
            113 => Self::InKeyword,
            114 => Self::MatchKeyword,
            115 => Self::NoneKeyword,
            116 => Self::BlocksKeyword,
            117 => Self::InlineKeyword,
            118 => Self::Identifier,
            119 => Self::IntegerLiteral,
            120 => Self::DecimalLiteral,
            121 => Self::LengthLiteral,
            122 => Self::StringLiteral,
            123 => Self::ColorLiteral,
            124 => Self::HeadingMarker,
            125 => Self::UnorderedListMarker,
            126 => Self::Escape,
            127 => Self::Text,
            128 => Self::ProseText,
            129 => Self::Whitespace,
            130 => Self::Newline,
            131 => Self::LineComment,
            132 => Self::ErrorToken,
            133 => Self::BreakBlock,
            134 => Self::InlineBreak,
            135 => Self::InlineTab,
            136 => Self::Link,
            137 => Self::Numbering,
            138 => Self::NumberingProperty,
            139 => Self::Settings,
            140 => Self::SettingsProperty,
            141 => Self::InlineSymbol,
            142 => Self::MathBlock,
            143 => Self::InlineMath,
            144 => Self::Dollar,
            145 => Self::DoubleDollar,
            146 => Self::MathContent,
            147 => Self::Import,
            148 => Self::Preset,
            149 => Self::PresetProperty,
            150 => Self::IncludeDirective,
            151 => Self::ChildrenDirective,
            152 => Self::BlockCallBody,
            153 => Self::Bibliography,
            154 => Self::BibliographyProperty,
            155 => Self::Caption,
            156 => Self::BibliographyBlock,
            157 => Self::Cite,
            158 => Self::ProseScope,
            159 => Self::CodeBlock,
            160 => Self::CodeContent,
            _ => unreachable!("green trees contain only Word DSL syntax kinds"),
        }
    }

    pub(crate) const fn description(self) -> &'static str {
        match self {
            Self::Root => "source file",
            Self::Preamble => "code preamble",
            Self::Document => "document",
            Self::Section => "section",
            Self::Header => "header region",
            Self::Footer => "footer region",
            Self::Paragraph => "paragraph",
            Self::ProseParagraph => "prose paragraph",
            Self::ProseLine => "prose line",
            Self::EscapedProseLine => "escaped prose line",
            Self::Heading => "heading",
            Self::List => "list",
            Self::ListItem => "list item",
            Self::OrderedListMarker => "ordered list marker",
            Self::Table => "table",
            Self::TableHeader => "table header",
            Self::TableRow => "table row",
            Self::TableCell => "table cell",
            Self::Image => "image",
            Self::Textbox => "textbox",
            Self::Toc => "table of contents",
            Self::ContentControl => "content control",
            Self::IfBlock => "conditional block",
            Self::IfBranch => "if branch",
            Self::ElseBranch => "else branch",
            Self::ForBlock => "finite loop block",
            Self::ForBody => "for body",
            Self::MatchBlock => "match block",
            Self::MatchArm => "match arm",
            Self::MatchPattern => "match pattern",
            Self::BlockCall => "block component call",
            Self::InlineSequence => "inline content",
            Self::InlineText => "inline text",
            Self::Strong => "strong inline content",
            Self::Emphasis => "emphasized inline content",
            Self::Underline => "underlined inline content",
            Self::Superscript => "superscript inline content",
            Self::Subscript => "subscript inline content",
            Self::Strikethrough => "struck inline content",
            Self::Span => "character span",
            Self::Bookmark => "bookmark",
            Self::Comment => "comment",
            Self::Revision => "revision",
            Self::Note => "note",
            Self::FieldInterpolation => "field interpolation",
            Self::FieldCall => "field call",
            Self::ValueInterpolation => "value interpolation",
            Self::Metadata => "metadata declaration",
            Self::MetadataProperty => "metadata property",
            Self::Theme => "theme declaration",
            Self::ThemeProperty => "theme property",
            Self::Style => "style declaration",
            Self::StyleProperty => "style property",
            Self::DataStore => "data store declaration",
            Self::DataStoreProperty => "data store property",
            Self::Params => "parameter declaration",
            Self::ParamProperty => "parameter",
            Self::EnumDeclaration => "enum declaration",
            Self::EnumVariant => "enum variant",
            Self::LetDeclaration => "immutable binding",
            Self::FunctionDeclaration => "function declaration",
            Self::ComponentDeclaration => "component declaration",
            Self::CallableParameter => "callable parameter",
            Self::TypeExpression => "type expression",
            Self::TypeField => "record type field",
            Self::ArgumentList => "argument list",
            Self::NamedArgument => "named argument",
            Self::PositionalArgument => "positional argument",
            Self::Expression => "expression",
            Self::ListExpression => "list expression",
            Self::ListComprehensionExpression => "list comprehension",
            Self::RecordExpression => "record expression",
            Self::QualifiedNameExpression => "qualified name",
            Self::DotVariantExpression => "enum variant",
            Self::IntegerRangeExpression => "inclusive integer range",
            Self::CallExpression => "call expression",
            Self::IfExpression => "conditional expression",
            Self::MatchExpression => "match expression",
            Self::PreambleFence => "`---`",
            Self::At => "`@`",
            Self::LeftBrace => "`{`",
            Self::RightBrace => "`}`",
            Self::LeftBracket => "`[`",
            Self::RightBracket => "`]`",
            Self::LeftParen => "`(`",
            Self::RightParen => "`)`",
            Self::Colon => "`:`",
            Self::Comma => "`,`",
            Self::Dot => "`.`",
            Self::OptionalDot => "`?.`",
            Self::RangeInclusive => "`..=`",
            Self::Arrow => "`->`",
            Self::FatArrow => "`=>`",
            Self::Equals => "`=`",
            Self::EqEq => "`==`",
            Self::NotEq => "`!=`",
            Self::Bang => "`!`",
            Self::Plus => "`+`",
            Self::Minus => "`-`",
            Self::Asterisk => "`*`",
            Self::AmpAmp => "`&&`",
            Self::PipePipe => "`||`",
            Self::Less => "`<`",
            Self::LessEq => "`<=`",
            Self::Greater => "`>`",
            Self::GreaterEq => "`>=`",
            Self::Coalesce => "`??`",
            Self::Underscore => "`_`",
            Self::Caret => "`^`",
            Self::Tilde => "`~`",
            Self::IfKeyword => "`if`",
            Self::ElseKeyword => "`else`",
            Self::ForKeyword => "`for`",
            Self::InKeyword => "`in`",
            Self::MatchKeyword => "`match`",
            Self::NoneKeyword => "`none`",
            Self::BlocksKeyword => "`blocks`",
            Self::InlineKeyword => "`inline`",
            Self::Identifier => "identifier",
            Self::IntegerLiteral => "integer literal",
            Self::DecimalLiteral => "decimal literal",
            Self::LengthLiteral => "length literal",
            Self::StringLiteral => "string literal",
            Self::ColorLiteral => "color literal",
            Self::HeadingMarker => "heading marker",
            Self::UnorderedListMarker => "`-`",
            Self::Escape => "escape",
            Self::Text => "inline text",
            Self::ProseText => "prose text",
            Self::Whitespace => "whitespace",
            Self::Newline => "newline",
            Self::LineComment => "line comment",
            Self::ErrorToken => "unrecognized character",
            Self::BreakBlock => "break",
            Self::InlineBreak => "inline break",
            Self::InlineTab => "tab",
            Self::Link => "link",
            Self::Numbering => "numbering declaration",
            Self::NumberingProperty => "numbering property",
            Self::Settings => "settings declaration",
            Self::SettingsProperty => "settings property",
            Self::InlineSymbol => "symbol",
            Self::MathBlock => "display math block",
            Self::InlineMath => "inline math",
            Self::Dollar => "`$`",
            Self::DoubleDollar => "`$$`",
            Self::MathContent => "math expression",
            Self::Import => "import declaration",
            Self::Preset => "preset declaration",
            Self::PresetProperty => "preset property",
            Self::IncludeDirective => "include directive",
            Self::ChildrenDirective => "children directive",
            Self::BlockCallBody => "component call body",
            Self::Bibliography => "bibliography declaration",
            Self::BibliographyProperty => "bibliography property",
            Self::Caption => "caption",
            Self::BibliographyBlock => "bibliography block",
            Self::Cite => "citation",
            Self::ProseScope => "prose scope",
            Self::CodeBlock => "code block",
            Self::CodeContent => "code listing",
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

    fn preamble_children(&self) -> impl Iterator<Item = SyntaxNode> {
        self.syntax()
            .children()
            .find(|node| node.kind() == SyntaxKind::Preamble)
            .into_iter()
            .flat_map(|preamble| preamble.children())
    }

    pub(crate) fn imports(&self) -> impl Iterator<Item = Import> {
        self.preamble_children().filter_map(Import::cast)
    }

    pub(crate) fn presets(&self) -> impl Iterator<Item = Preset> {
        self.preamble_children().filter_map(Preset::cast)
    }

    pub(crate) fn bibliographies(&self) -> impl Iterator<Item = BibliographyDecl> {
        self.preamble_children().filter_map(BibliographyDecl::cast)
    }

    pub(crate) fn metadata(&self) -> impl Iterator<Item = Metadata> {
        self.preamble_children().filter_map(Metadata::cast)
    }

    pub(crate) fn settings(&self) -> impl Iterator<Item = Settings> {
        self.preamble_children().filter_map(Settings::cast)
    }

    pub(crate) fn themes(&self) -> impl Iterator<Item = Theme> {
        self.preamble_children().filter_map(Theme::cast)
    }

    pub(crate) fn styles(&self) -> impl Iterator<Item = Style> {
        self.preamble_children().filter_map(Style::cast)
    }

    pub(crate) fn data_stores(&self) -> impl Iterator<Item = DataStore> {
        self.preamble_children().filter_map(DataStore::cast)
    }

    pub(crate) fn numberings(&self) -> impl Iterator<Item = Numbering> {
        self.preamble_children().filter_map(Numbering::cast)
    }

    pub(crate) fn params(&self) -> impl Iterator<Item = Params> {
        self.preamble_children().filter_map(Params::cast)
    }

    pub(crate) fn enums(&self) -> impl Iterator<Item = EnumDeclaration> {
        self.preamble_children().filter_map(EnumDeclaration::cast)
    }

    pub(crate) fn lets(&self) -> impl Iterator<Item = LetDeclaration> {
        self.preamble_children().filter_map(LetDeclaration::cast)
    }

    pub(crate) fn functions(&self) -> impl Iterator<Item = FunctionDeclaration> {
        self.preamble_children()
            .filter_map(FunctionDeclaration::cast)
    }

    pub(crate) fn components(&self) -> impl Iterator<Item = ComponentDeclaration> {
        self.preamble_children()
            .filter_map(ComponentDeclaration::cast)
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
