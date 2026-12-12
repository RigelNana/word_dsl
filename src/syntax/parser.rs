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
    List,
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
    ProseScope,
    Section,
    Header,
    Footer,
    Heading,
    UnorderedListItem,
    OrderedListItem,
    List,
    Table,
    TableHeader,
    Image,
    Textbox,
    Math,
    Code,
    Toc,
    Caption,
    Bibliography,
    Break,
    Item,
    ContentControl,
    Row,
    Cell,
    If,
    For,
    Match,
    Call,
    Include,
    Children,
    CloseBlock,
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
        if self.at(SyntaxKind::PreambleFence) {
            self.parse_preamble();
            self.eat_root_layout();
        }
        if self.at_directive_name(self.position, "document") {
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
            Some(SyntaxKind::Escape) => MarkupLine::EscapedProse,
            Some(SyntaxKind::LineComment) => MarkupLine::Comment,
            Some(SyntaxKind::Newline) => MarkupLine::Blank,
            None if position > self.position => MarkupLine::Blank,
            None => MarkupLine::End,
            Some(SyntaxKind::RightBrace) => MarkupLine::CloseBlock,
            Some(SyntaxKind::HeadingMarker) => MarkupLine::Heading,
            Some(SyntaxKind::UnorderedListMarker) => MarkupLine::UnorderedListItem,
            Some(SyntaxKind::IntegerLiteral) if self.is_ordered_list_marker_at(position) => {
                MarkupLine::OrderedListItem
            }
            Some(SyntaxKind::DoubleDollar) => MarkupLine::Math,
            Some(SyntaxKind::At) => self.classify_at_line(position),
            Some(
                SyntaxKind::ProseText
                | SyntaxKind::Text
                | SyntaxKind::Dollar
                | SyntaxKind::Asterisk
                | SyntaxKind::Underscore
                | SyntaxKind::Caret
                | SyntaxKind::Tilde,
            ) => MarkupLine::Prose,
            Some(_) => MarkupLine::Other,
        }
    }

    fn classify_at_line(&self, at_pos: usize) -> MarkupLine {
        let Some(next) = self.tokens.get(at_pos + 1).copied() else {
            return MarkupLine::Other;
        };
        match next.kind() {
            SyntaxKind::LeftBrace => MarkupLine::Prose,
            SyntaxKind::IfKeyword => MarkupLine::If,
            SyntaxKind::ForKeyword => MarkupLine::For,
            SyntaxKind::MatchKeyword => MarkupLine::Match,
            SyntaxKind::ElseKeyword => MarkupLine::Other,
            SyntaxKind::Identifier => {
                let name = next.text(self.source);
                if let Some(second) = self.dotted_second_identifier(at_pos + 1) {
                    return match (name, second.text(self.source)) {
                        ("word", "toc" | "tof" | "tot" | "list_of") => MarkupLine::Toc,
                        ("word", _) => MarkupLine::Prose,
                        ("sdt", _) => {
                            if self.sdt_uses_block_body(at_pos + 4) {
                                MarkupLine::ContentControl
                            } else {
                                MarkupLine::Prose
                            }
                        }
                        _ if self.is_standalone_block_call(at_pos + 1) => MarkupLine::Call,
                        _ => MarkupLine::Prose,
                    };
                }
                match name {
                    "section" => MarkupLine::Section,
                    "header" => MarkupLine::Header,
                    "footer" => MarkupLine::Footer,
                    "include" => MarkupLine::Include,
                    "children" => MarkupLine::Children,
                    "p" => MarkupLine::Paragraph,
                    "prose" => MarkupLine::ProseScope,
                    "caption" => MarkupLine::Caption,
                    "bibliography" => MarkupLine::Bibliography,
                    "heading" => MarkupLine::Heading,
                    "list" => MarkupLine::List,
                    "item" => MarkupLine::Item,
                    "table" => MarkupLine::Table,
                    "thead" => MarkupLine::TableHeader,
                    "row" => MarkupLine::Row,
                    "cell" => MarkupLine::Cell,
                    "image" => {
                        if self.is_standalone_image(at_pos + 1) {
                            MarkupLine::Image
                        } else {
                            MarkupLine::Prose
                        }
                    }
                    "textbox" => MarkupLine::Textbox,
                    "code" => MarkupLine::Code,
                    "math" => {
                        if self.is_math_block_directive(at_pos + 1) {
                            MarkupLine::Math
                        } else {
                            MarkupLine::Prose
                        }
                    }
                    "span" | "bookmark" | "comment" | "ins" | "del" | "footnote" | "endnote"
                    | "br" | "tab" | "link" | "symbol" | "cite" => MarkupLine::Prose,
                    "page_break" | "column_break" => {
                        if self.is_standalone_break(at_pos + 1) {
                            MarkupLine::Break
                        } else {
                            MarkupLine::Prose
                        }
                    }
                    "document" => MarkupLine::Other,
                    _ if self.is_standalone_block_call(at_pos + 1) => MarkupLine::Call,
                    _ => MarkupLine::Prose,
                }
            }
            _ => MarkupLine::Other,
        }
    }

    fn is_ordered_list_marker_at(&self, position: usize) -> bool {
        matches!(
            self.tokens.get(position..position + 3),
            Some([num, dot, ws])
                if num.kind() == SyntaxKind::IntegerLiteral
                    && dot.kind() == SyntaxKind::Dot
                    && ws.kind() == SyntaxKind::Whitespace
        )
    }

    fn sdt_uses_block_body(&self, after_kind_pos: usize) -> bool {
        let mut cursor = after_kind_pos;
        while self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::Whitespace) {
            cursor += 1;
        }
        if self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::LeftParen) {
            cursor = self.skip_balanced_parens(cursor);
        }
        while self
            .tokens
            .get(cursor)
            .map(|t| t.kind())
            .is_some_and(Self::is_root_layout)
        {
            cursor += 1;
        }
        self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::LeftBrace)
    }

    fn is_standalone_image(&self, ident_pos: usize) -> bool {
        let mut cursor = ident_pos + 1;
        while self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::Whitespace) {
            cursor += 1;
        }
        if self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::LeftParen) {
            cursor = self.skip_balanced_parens(cursor);
        }
        while self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::Whitespace) {
            cursor += 1;
        }
        matches!(
            self.tokens.get(cursor).map(|t| t.kind()),
            None | Some(SyntaxKind::Newline | SyntaxKind::LineComment | SyntaxKind::RightBrace)
        )
    }

    fn is_math_block_directive(&self, ident_pos: usize) -> bool {
        let mut cursor = ident_pos + 1;
        while self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::Whitespace) {
            cursor += 1;
        }
        let had_parens = if self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::LeftParen)
        {
            cursor = self.skip_balanced_parens(cursor);
            true
        } else {
            false
        };
        let mut after_layout = cursor;
        while self
            .tokens
            .get(after_layout)
            .map(|t| t.kind())
            .is_some_and(Self::is_root_layout)
        {
            after_layout += 1;
        }
        if self.tokens.get(after_layout).map(|t| t.kind()) == Some(SyntaxKind::LeftBrace) {
            return true;
        }
        if !had_parens {
            return false;
        }
        while self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::Whitespace) {
            cursor += 1;
        }
        matches!(
            self.tokens.get(cursor).map(|t| t.kind()),
            None | Some(SyntaxKind::Newline | SyntaxKind::LineComment | SyntaxKind::RightBrace)
        )
    }

    fn is_standalone_break(&self, ident_pos: usize) -> bool {
        let mut cursor = ident_pos + 1;
        if self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::LeftParen) {
            cursor = self.skip_balanced_parens(cursor);
        }
        while self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::Whitespace) {
            cursor += 1;
        }
        matches!(
            self.tokens.get(cursor).map(|t| t.kind()),
            None | Some(SyntaxKind::Newline | SyntaxKind::LineComment | SyntaxKind::RightBrace)
        )
    }

    fn is_standalone_block_call(&self, ident_pos: usize) -> bool {
        let mut cursor = ident_pos + 1;
        // Skip optional `.ident` module alias segments (e.g., `heu.cover`).
        while matches!(
            self.tokens.get(cursor..cursor + 2),
            Some([dot, seg])
                if dot.kind() == SyntaxKind::Dot && seg.kind() == SyntaxKind::Identifier
        ) {
            cursor += 2;
        }
        let had_parens = if self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::LeftParen)
        {
            cursor = self.skip_balanced_parens(cursor);
            true
        } else {
            false
        };
        while self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::Whitespace) {
            cursor += 1;
        }
        if self.tokens.get(cursor).map(|t| t.kind()) == Some(SyntaxKind::LeftBrace) {
            return true;
        }
        if !had_parens {
            return false;
        }
        matches!(
            self.tokens.get(cursor).map(|t| t.kind()),
            None | Some(SyntaxKind::Newline | SyntaxKind::LineComment | SyntaxKind::RightBrace)
        )
    }

    pub(super) fn is_call_expression_at(&self, start_pos: usize) -> bool {
        if self.tokens.get(start_pos).map(|t| t.kind()) != Some(SyntaxKind::Identifier) {
            return false;
        }
        let mut cursor = start_pos + 1;
        loop {
            let after_ws = self.skip_expression_layout_from(cursor);
            if self.tokens.get(after_ws).map(|t| t.kind()) == Some(SyntaxKind::LeftParen) {
                return true;
            }
            if self.tokens.get(after_ws).map(|t| t.kind()) == Some(SyntaxKind::Dot) {
                let after_dot = self.skip_expression_layout_from(after_ws + 1);
                if self.tokens.get(after_dot).map(|t| t.kind()) == Some(SyntaxKind::Identifier) {
                    cursor = after_dot + 1;
                    continue;
                }
            }
            return false;
        }
    }

    fn skip_expression_layout_from(&self, mut cursor: usize) -> usize {
        while self
            .tokens
            .get(cursor)
            .map(|token| token.kind())
            .is_some_and(Self::is_root_layout)
        {
            cursor += 1;
        }
        cursor
    }

    fn skip_balanced_parens(&self, start_lparen: usize) -> usize {
        let mut depth = 0_u32;
        let mut cursor = start_lparen;
        while let Some(token) = self.tokens.get(cursor) {
            match token.kind() {
                SyntaxKind::LeftParen => depth += 1,
                SyntaxKind::RightParen => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return cursor + 1;
                    }
                }
                _ => {}
            }
            cursor += 1;
        }
        cursor
    }

    pub(super) fn dotted_second_identifier(&self, first_ident_pos: usize) -> Option<Token> {
        let dot = self.tokens.get(first_ident_pos + 1)?;
        let second = self.tokens.get(first_ident_pos + 2)?;
        (dot.kind() == SyntaxKind::Dot && second.kind() == SyntaxKind::Identifier)
            .then_some(*second)
    }

    pub(super) fn at_directive_name(&self, pos: usize, expected: &str) -> bool {
        matches!(
            self.tokens.get(pos..pos + 2),
            Some([at, ident])
                if at.kind() == SyntaxKind::At
                    && ident.kind() == SyntaxKind::Identifier
                    && ident.text(self.source) == expected
        )
    }

    pub(super) fn at_identifier_text(&self, expected: &str) -> bool {
        self.tokens.get(self.position).is_some_and(|token| {
            token.kind() == SyntaxKind::Identifier && token.text(self.source) == expected
        })
    }

    pub(super) fn at_variant_name(&self) -> bool {
        self.current_kind().is_some_and(Self::is_variant_name_kind)
    }

    pub(super) fn expect_variant_name(&mut self) -> bool {
        if self.at_variant_name() {
            self.bump();
            true
        } else {
            self.expected(SyntaxKind::Identifier);
            false
        }
    }

    pub(super) const fn is_variant_name_kind(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            SyntaxKind::Identifier
                | SyntaxKind::NoneKeyword
                | SyntaxKind::IfKeyword
                | SyntaxKind::ElseKeyword
                | SyntaxKind::ForKeyword
                | SyntaxKind::InKeyword
                | SyntaxKind::MatchKeyword
                | SyntaxKind::BlocksKeyword
                | SyntaxKind::InlineKeyword
        )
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

    fn eat_expression_layout_tracking_newline(&mut self) -> bool {
        let mut saw_newline = false;
        while let Some(kind) = self
            .current_kind()
            .filter(|kind| Self::is_root_layout(*kind))
        {
            if kind == SyntaxKind::Newline {
                saw_newline = true;
            }
            self.bump();
        }
        saw_newline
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

    fn position_after_horizontal_whitespace(&self) -> usize {
        let mut position = self.position;
        while self.tokens.get(position).copied().map(Token::kind) == Some(SyntaxKind::Whitespace) {
            position += 1;
        }
        position
    }

    fn leading_indent_columns(&self) -> usize {
        let mut columns = 0;
        let mut position = self.position;
        while let Some(token) = self
            .tokens
            .get(position)
            .copied()
            .filter(|token| token.kind() == SyntaxKind::Whitespace)
        {
            for ch in token.text(self.source).chars() {
                if ch == '\t' {
                    columns = (columns / 4 + 1) * 4;
                } else {
                    columns += 1;
                }
            }
            position += 1;
        }
        columns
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
