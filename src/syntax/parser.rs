use rowan::GreenNodeBuilder;

use super::lexer::Token;
use super::{SyntaxKind, WordLanguage};
use crate::diagnostic::Diagnostic;
use crate::source::SourceSpan;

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
enum MarkupLine {
    Prose,
    EscapedProse,
    Comment,
    Blank,
    Paragraph,
    CloseDocument,
    Other,
    End,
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
        if self.first_non_layout_kind() == Some(SyntaxKind::DocumentKeyword) {
            self.eat_root_layout();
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

    fn parse_explicit_document(&mut self) {
        self.start(SyntaxKind::Document);
        self.bump();
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::LeftBrace);
        self.parse_document_body(true);
        self.expect(SyntaxKind::RightBrace);
        self.finish();
    }

    fn parse_implicit_document(&mut self) {
        self.start(SyntaxKind::Document);
        self.parse_document_body(false);
        self.finish();
    }

    fn parse_document_body(&mut self, explicit: bool) {
        loop {
            match self.markup_line() {
                MarkupLine::Prose | MarkupLine::EscapedProse => self.parse_prose_paragraph(),
                MarkupLine::Paragraph => self.parse_paragraph(),
                MarkupLine::Comment | MarkupLine::Blank => self.consume_layout_line(),
                MarkupLine::CloseDocument if explicit => {
                    self.eat_horizontal_whitespace();
                    break;
                }
                MarkupLine::End => break,
                MarkupLine::CloseDocument | MarkupLine::Other => {
                    self.eat_horizontal_whitespace();
                    self.unexpected_current();
                    self.bump();
                }
            }
        }
    }

    fn parse_paragraph(&mut self) {
        self.start(SyntaxKind::Paragraph);
        self.eat_horizontal_whitespace();
        self.bump();
        self.eat_horizontal_whitespace();
        if !self.expect(SyntaxKind::LeftBracket) {
            self.finish();
            return;
        }
        if self.at(SyntaxKind::Text) {
            self.bump();
        }
        self.expect(SyntaxKind::RightBracket);
        self.finish();
    }

    fn parse_prose_paragraph(&mut self) {
        self.start(SyntaxKind::ProseParagraph);
        loop {
            match self.markup_line() {
                MarkupLine::Prose => self.parse_prose_line(false),
                MarkupLine::EscapedProse => self.parse_prose_line(true),
                MarkupLine::Comment => self.consume_layout_line(),
                _ => break,
            }
        }
        self.finish();
    }

    fn parse_prose_line(&mut self, escaped: bool) {
        self.start(if escaped {
            SyntaxKind::EscapedProseLine
        } else {
            SyntaxKind::ProseLine
        });
        self.eat_horizontal_whitespace();
        if escaped {
            self.expect(SyntaxKind::Escape);
            if self.at(SyntaxKind::ProseText) {
                self.bump();
            }
        } else {
            self.expect(SyntaxKind::ProseText);
        }
        if self.at(SyntaxKind::Newline) {
            self.bump();
        }
        self.finish();
    }

    fn markup_line(&self) -> MarkupLine {
        let position = self.position_after_horizontal_whitespace();
        match self.tokens.get(position).copied().map(Token::kind) {
            Some(SyntaxKind::ProseText) => MarkupLine::Prose,
            Some(SyntaxKind::Escape) => MarkupLine::EscapedProse,
            Some(SyntaxKind::LineComment) => MarkupLine::Comment,
            Some(SyntaxKind::Newline) | None if position > self.position => MarkupLine::Blank,
            Some(SyntaxKind::Newline) => MarkupLine::Blank,
            Some(SyntaxKind::ParagraphKeyword) => MarkupLine::Paragraph,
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

    fn first_non_layout_kind(&self) -> Option<SyntaxKind> {
        self.tokens
            .iter()
            .copied()
            .map(Token::kind)
            .find(|kind| !Self::is_root_layout(*kind))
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
        self.position == self.tokens.len()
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
