use rowan::GreenNodeBuilder;

use super::lexer::Token;
use super::{SyntaxKind, WordLanguage};
use crate::diagnostic::Diagnostic;
use crate::source::SourceSpan;

mod blocks;
mod declarations;
mod expression;
mod inline;

pub(super) struct Parsed {
    pub(super) green: rowan::GreenNode,
    pub(super) diagnostics: Vec<Diagnostic>,
}

enum Event {
    Start(SyntaxKind),
    Token(usize),
    Finish,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BodyContext {
    Document,
    Table,
    TableRow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MarkupLine {
    Prose,
    EscapedProse,
    Comment,
    Blank,
    Paragraph,
    Section,
    Header,
    Footer,
    Heading,
    UnorderedListItem,
    OrderedListItem,
    List,
    Table,
    Image,
    Textbox,
    Toc,
    Item,
    ContentControl,
    Row,
    Cell,
    If,
    For,
    Match,
    Call,
    CloseDocument,
    Other,
    End,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum InlineStyle {
    Strong,
    Emphasis,
    Underline,
    Superscript,
    Subscript,
    Strikethrough,
}

impl InlineStyle {
    const fn syntax_kind(self) -> SyntaxKind {
        match self {
            Self::Strong => SyntaxKind::Strong,
            Self::Emphasis => SyntaxKind::Emphasis,
            Self::Underline => SyntaxKind::Underline,
            Self::Superscript => SyntaxKind::Superscript,
            Self::Subscript => SyntaxKind::Subscript,
            Self::Strikethrough => SyntaxKind::Strikethrough,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct OpenDelimiter {
    start: usize,
    width: usize,
    style: InlineStyle,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct InlinePair {
    close_start: usize,
    width: usize,
    style: InlineStyle,
}

pub(super) struct Parser<'source, 'tokens> {
    source: &'source str,
    tokens: &'tokens [Token],
    position: usize,
    events: Vec<Event>,
    diagnostics: Vec<Diagnostic>,
}

impl<'source, 'tokens> Parser<'source, 'tokens> {
    pub(super) fn new(source: &'source str, tokens: &'tokens [Token]) -> Self {
        Self {
            source,
            tokens,
            position: 0,
            events: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    pub(super) fn parse(mut self) -> Parsed {
        self.start(SyntaxKind::Root);
        self.eat_root_layout();
        while matches!(
            self.current_kind(),
            Some(
                SyntaxKind::MetadataKeyword
                    | SyntaxKind::ThemeKeyword
                    | SyntaxKind::StyleKeyword
                    | SyntaxKind::DataStoreKeyword
                    | SyntaxKind::ParamsKeyword
                    | SyntaxKind::EnumKeyword
                    | SyntaxKind::LetKeyword
                    | SyntaxKind::FnKeyword
                    | SyntaxKind::ComponentKeyword
            )
        ) {
            match self.current_kind() {
                Some(SyntaxKind::MetadataKeyword) => self.parse_metadata(),
                Some(SyntaxKind::ThemeKeyword) => self.parse_theme(),
                Some(SyntaxKind::StyleKeyword) => self.parse_style(),
                Some(SyntaxKind::DataStoreKeyword) => self.parse_data_store(),
                Some(SyntaxKind::ParamsKeyword) => self.parse_params(),
                Some(SyntaxKind::EnumKeyword) => self.parse_enum_declaration(),
                Some(SyntaxKind::LetKeyword) => self.parse_let(),
                Some(SyntaxKind::FnKeyword) => self.parse_function_declaration(),
                Some(SyntaxKind::ComponentKeyword) => self.parse_component_declaration(),
                _ => unreachable!("declaration loop only accepts declaration keywords"),
            }
            self.eat_root_layout();
        }
        if self.at(SyntaxKind::DocumentKeyword) {
            self.parse_explicit_document();
            self.eat_root_layout();
            while !self.at_end() {
                self.unexpected_current();
                self.bump();
            }
        } else {
            self.parse_implicit_document();
        }
        self.finish();

        let mut builder = GreenNodeBuilder::new();
        for event in self.events {
            match event {
                Event::Start(kind) => {
                    builder.start_node(<WordLanguage as rowan::Language>::kind_to_raw(kind));
                }
                Event::Token(index) => {
                    let token = self.tokens[index];
                    builder.token(
                        <WordLanguage as rowan::Language>::kind_to_raw(token.kind()),
                        token.text(self.source),
                    );
                }
                Event::Finish => builder.finish_node(),
            }
        }

        Parsed {
            green: builder.finish(),
            diagnostics: self.diagnostics,
        }
    }

    fn markup_line(&self) -> MarkupLine {
        let position = self.position_after_horizontal_whitespace();
        match self.tokens.get(position).copied().map(Token::kind) {
            Some(SyntaxKind::ProseText | SyntaxKind::Asterisk | SyntaxKind::InterpolationStart) => {
                MarkupLine::Prose
            }
            Some(SyntaxKind::Escape) => MarkupLine::EscapedProse,
            Some(SyntaxKind::LineComment) => MarkupLine::Comment,
            Some(SyntaxKind::Newline) | None if position > self.position => MarkupLine::Blank,
            Some(SyntaxKind::Newline) => MarkupLine::Blank,
            Some(SyntaxKind::ParagraphKeyword) => MarkupLine::Paragraph,
            Some(SyntaxKind::SectionKeyword) => MarkupLine::Section,
            Some(SyntaxKind::HeaderKeyword) => MarkupLine::Header,
            Some(SyntaxKind::FooterKeyword) => MarkupLine::Footer,
            Some(SyntaxKind::HeadingMarker | SyntaxKind::HeadingKeyword) => MarkupLine::Heading,
            Some(SyntaxKind::UnorderedListMarker) => MarkupLine::UnorderedListItem,
            Some(SyntaxKind::IntegerLiteral) => MarkupLine::OrderedListItem,
            Some(SyntaxKind::ListKeyword) => MarkupLine::List,
            Some(SyntaxKind::ItemKeyword) => MarkupLine::Item,
            Some(SyntaxKind::IfKeyword) => MarkupLine::If,
            Some(SyntaxKind::ForKeyword) => MarkupLine::For,
            Some(SyntaxKind::MatchKeyword) => MarkupLine::Match,
            Some(SyntaxKind::ContentControlKeyword) => MarkupLine::ContentControl,
            Some(SyntaxKind::TableKeyword) => MarkupLine::Table,
            Some(SyntaxKind::ImageKeyword) => MarkupLine::Image,
            Some(SyntaxKind::TextboxKeyword) => MarkupLine::Textbox,
            Some(SyntaxKind::RowKeyword) => MarkupLine::Row,
            Some(SyntaxKind::CellKeyword) => MarkupLine::Cell,
            Some(SyntaxKind::Identifier) if self.is_word_toc_line(position) => MarkupLine::Toc,
            Some(SyntaxKind::Identifier)
                if self.kind_after_expression_layout(position + 1)
                    == Some(SyntaxKind::LeftParen) =>
            {
                MarkupLine::Call
            }
            Some(SyntaxKind::RightBrace) => MarkupLine::CloseDocument,
            None => MarkupLine::End,
            Some(_) => MarkupLine::Other,
        }
    }

    fn consume_layout_line(&mut self) {
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LineComment) {
            self.bump();
        }
        if self.at(SyntaxKind::Newline) {
            self.bump();
        }
    }

    fn eat_root_layout(&mut self) {
        while self.current_kind().is_some_and(Self::is_root_layout) {
            self.bump();
        }
    }

    fn eat_horizontal_whitespace(&mut self) {
        while self.at(SyntaxKind::Whitespace) {
            self.bump();
        }
    }

    fn eat_expression_layout(&mut self) {
        while self.current_kind().is_some_and(Self::is_root_layout) {
            self.bump();
        }
    }
    fn kind_after_expression_layout(&self, mut position: usize) -> Option<SyntaxKind> {
        while self
            .tokens
            .get(position)
            .copied()
            .map(Token::kind)
            .is_some_and(Self::is_root_layout)
        {
            position += 1;
        }
        self.tokens.get(position).copied().map(Token::kind)
    }

    fn is_word_toc_line(&self, position: usize) -> bool {
        let tokens = &self.tokens[position..];
        matches!(
            tokens,
            [namespace, dot, method, ..]
                if namespace.kind() == SyntaxKind::Identifier
                    && namespace.text(self.source) == "word"
                    && dot.kind() == SyntaxKind::Dot
                    && method.kind() == SyntaxKind::Identifier
                    && method.text(self.source) == "toc"
        )
    }

    fn position_after_horizontal_whitespace(&self) -> usize {
        let mut position = self.position;
        while self.tokens.get(position).copied().map(Token::kind) == Some(SyntaxKind::Whitespace) {
            position += 1;
        }
        position
    }

    const fn is_root_layout(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            SyntaxKind::Whitespace | SyntaxKind::Newline | SyntaxKind::LineComment
        )
    }

    fn expect(&mut self, kind: SyntaxKind) -> bool {
        if self.at(kind) {
            self.bump();
            true
        } else {
            self.expected(kind);
            false
        }
    }

    fn expected_description(&mut self, expected: &str) {
        self.diagnostics
            .push(Diagnostic::expected(expected, self.current_span()));
    }

    fn expected(&mut self, kind: SyntaxKind) {
        self.diagnostics.push(Diagnostic::expected(
            kind.description(),
            self.current_span(),
        ));
    }

    fn unexpected_current(&mut self) {
        let description = self
            .current_kind()
            .map_or("end of source", SyntaxKind::description);
        self.diagnostics
            .push(Diagnostic::unexpected(description, self.current_span()));
    }

    fn at(&self, kind: SyntaxKind) -> bool {
        self.current_kind() == Some(kind)
    }

    fn at_end(&self) -> bool {
        self.position >= self.tokens.len()
    }

    fn current_kind(&self) -> Option<SyntaxKind> {
        self.tokens.get(self.position).copied().map(Token::kind)
    }

    fn current_span(&self) -> SourceSpan {
        self.tokens.get(self.position).copied().map_or_else(
            || SourceSpan::empty(self.source.len() as u32),
            |token| SourceSpan::from_range(token.range()),
        )
    }

    fn start(&mut self, kind: SyntaxKind) {
        self.events.push(Event::Start(kind));
    }

    fn bump(&mut self) {
        self.events.push(Event::Token(self.position));
        self.position += 1;
    }

    fn finish(&mut self) {
        self.events.push(Event::Finish);
    }
}
