use text_size::{TextRange, TextSize};

mod code;
mod markup;

use super::SyntaxKind;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Token {
    kind: SyntaxKind,
    range: TextRange,
}

impl Token {
    pub(super) const fn kind(self) -> SyntaxKind {
        self.kind
    }

    pub(super) const fn range(self) -> TextRange {
        self.range
    }

    pub(super) fn text(self, source: &str) -> &str {
        let start = u32::from(self.range.start()) as usize;
        let end = u32::from(self.range.end()) as usize;
        &source[start..end]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CodeKind {
    Preamble,
    Paren,
    InterpBrace,
    ControlHead { is_match: bool },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ComponentBodyState {
    None,
    SeenComponent,
    SeenArrow,
    ExpectBlocksBrace,
    ExpectInlineBracket,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct CodeFrame {
    pub(super) kind: CodeKind,
    pub(super) brace: u32,
    pub(super) paren: u32,
    pub(super) bracket: u32,
    pub(super) at_line_start: bool,
    pub(super) component_body: ComponentBodyState,
}

impl CodeFrame {
    pub(super) const fn preamble() -> Self {
        Self {
            kind: CodeKind::Preamble,
            brace: 0,
            paren: 0,
            bracket: 0,
            at_line_start: true,
            component_body: ComponentBodyState::None,
        }
    }

    pub(super) const fn paren() -> Self {
        Self {
            kind: CodeKind::Paren,
            brace: 0,
            paren: 1,
            bracket: 0,
            at_line_start: false,
            component_body: ComponentBodyState::None,
        }
    }

    pub(super) const fn interp_brace() -> Self {
        Self {
            kind: CodeKind::InterpBrace,
            brace: 1,
            paren: 0,
            bracket: 0,
            at_line_start: false,
            component_body: ComponentBodyState::None,
        }
    }

    pub(super) const fn control_head(is_match: bool) -> Self {
        Self {
            kind: CodeKind::ControlHead { is_match },
            brace: 0,
            paren: 0,
            bracket: 0,
            at_line_start: false,
            component_body: ComponentBodyState::None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum MarkupKind {
    Root,
    Block,
    BracketInline,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct MarkupFrame {
    pub(super) kind: MarkupKind,
    pub(super) at_line_start: bool,
    pub(super) nested_depth: u32,
    pub(super) reset_parent_line_start: bool,
}

impl MarkupFrame {
    pub(super) const fn root() -> Self {
        Self {
            kind: MarkupKind::Root,
            at_line_start: true,
            nested_depth: 0,
            reset_parent_line_start: false,
        }
    }

    pub(super) const fn block(reset_parent_line_start: bool) -> Self {
        Self {
            kind: MarkupKind::Block,
            at_line_start: true,
            nested_depth: 0,
            reset_parent_line_start,
        }
    }

    pub(super) const fn bracket_inline(reset_parent_line_start: bool) -> Self {
        Self {
            kind: MarkupKind::BracketInline,
            at_line_start: false,
            nested_depth: 0,
            reset_parent_line_start,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct DirectiveTail {
    pub(super) allow_bracket: bool,
    pub(super) allow_brace: bool,
    pub(super) exclusive_body: bool,
    pub(super) allow_ws_before_bracket: bool,
    pub(super) allow_ws_before_brace: bool,
    pub(super) allow_newline: bool,
    pub(super) reset_parent_line_start: bool,
    pub(super) sdt_mode: bool,
    pub(super) math_mode: bool,
    pub(super) code_mode: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LexFrame {
    Code(CodeFrame),
    MatchBody,
    Markup(MarkupFrame),
    DirectiveTail(DirectiveTail),
}

pub(super) struct Lexer<'source> {
    source: &'source str,
    cursor: usize,
    frames: Vec<LexFrame>,
    tokens: Vec<Token>,
}

impl<'source> Lexer<'source> {
    pub(super) fn new(source: &'source str) -> Self {
        Self {
            source,
            cursor: 0,
            frames: vec![LexFrame::Markup(MarkupFrame::root())],
            tokens: Vec::new(),
        }
    }

    pub(super) fn lex(mut self) -> Vec<Token> {
        self.lex_optional_leading_preamble();
        while self.cursor < self.source.len() {
            let Some(&frame) = self.frames.last() else {
                self.frames.push(LexFrame::Markup(MarkupFrame::root()));
                continue;
            };
            match frame {
                LexFrame::Code(_) => self.lex_code(),
                LexFrame::MatchBody => self.lex_match_body(),
                LexFrame::Markup(_) => self.lex_markup(),
                LexFrame::DirectiveTail(_) => self.lex_directive_tail(),
            }
        }
        self.tokens
    }

    fn lex_optional_leading_preamble(&mut self) {
        let mut probe = self.cursor;
        loop {
            let line_end = self.line_end_from(probe);
            let trimmed = self.source[probe..line_end].trim_matches(Self::is_horizontal_whitespace);
            if trimmed.is_empty() || trimmed.starts_with("//") {
                if line_end == self.source.len() {
                    return;
                }
                probe = self.advance_newline_from(line_end);
                continue;
            }
            if trimmed != "---" {
                return;
            }
            break;
        }

        // Emit leading trivia lines before the opening `---` fence.
        while self.cursor < probe {
            self.lex_leading_trivia_step();
        }

        let ws_start = self.cursor;
        self.eat_horizontal_whitespace();
        if self.cursor > ws_start {
            self.push_range(SyntaxKind::Whitespace, ws_start);
        }
        let fence_start = self.cursor;
        self.cursor += 3;
        self.push_range(SyntaxKind::PreambleFence, fence_start);
        let trailing_ws = self.cursor;
        self.eat_horizontal_whitespace();
        if self.cursor > trailing_ws {
            self.push_range(SyntaxKind::Whitespace, trailing_ws);
        }
        if self.current_character().is_some_and(Self::is_newline) {
            self.lex_newline_token();
        }
        self.frames.push(LexFrame::Code(CodeFrame::preamble()));
    }

    fn lex_leading_trivia_step(&mut self) {
        let start = self.cursor;
        let Some(character) = self.current_character() else {
            return;
        };
        if Self::is_newline(character) {
            self.lex_newline_token();
        } else if Self::is_horizontal_whitespace(character) {
            self.eat_horizontal_whitespace();
            self.push_range(SyntaxKind::Whitespace, start);
        } else if self.source[start..].starts_with("//") {
            self.cursor = self.line_end();
            self.push_range(SyntaxKind::LineComment, start);
        } else {
            self.advance_character();
            self.push_range(SyntaxKind::ErrorToken, start);
        }
    }

    pub(super) fn reset_enclosing_markup_line_start(&mut self) {
        if let Some(LexFrame::Markup(frame)) = self.frames.last_mut()
            && frame.kind != MarkupKind::BracketInline
        {
            frame.at_line_start = true;
        }
    }

    pub(super) fn lex_newline_token(&mut self) {
        let start = self.cursor;
        let Some(character) = self.current_character() else {
            return;
        };
        self.cursor += character.len_utf8();
        if character == '\r' && self.source[self.cursor..].starts_with('\n') {
            self.cursor += '\n'.len_utf8();
        }
        self.push_range(SyntaxKind::Newline, start);
    }

    pub(super) fn eat_horizontal_whitespace(&mut self) {
        while self
            .current_character()
            .is_some_and(Self::is_horizontal_whitespace)
        {
            self.advance_character();
        }
    }

    pub(super) fn push_character(&mut self, kind: SyntaxKind, start: usize, character: char) {
        self.cursor += character.len_utf8();
        self.push_range(kind, start);
    }

    pub(super) fn push_range(&mut self, kind: SyntaxKind, start: usize) {
        self.tokens.push(Token {
            kind,
            range: TextRange::new(
                TextSize::new(start as u32),
                TextSize::new(self.cursor as u32),
            ),
        });
    }

    pub(super) fn advance_character(&mut self) {
        if let Some(character) = self.current_character() {
            self.cursor += character.len_utf8();
        }
    }

    pub(super) fn current_character(&self) -> Option<char> {
        self.source[self.cursor..].chars().next()
    }

    pub(super) fn line_end(&self) -> usize {
        self.line_end_from(self.cursor)
    }

    pub(super) fn line_end_from(&self, offset: usize) -> usize {
        self.source[offset..]
            .char_indices()
            .find(|(_, character)| Self::is_newline(*character))
            .map_or(self.source.len(), |(relative, _)| offset + relative)
    }

    fn advance_newline_from(&self, offset: usize) -> usize {
        let rest = &self.source[offset..];
        if rest.starts_with("\r\n") {
            offset + 2
        } else if let Some(character) = rest.chars().next().filter(|ch| Self::is_newline(*ch)) {
            offset + character.len_utf8()
        } else {
            offset
        }
    }

    pub(super) const fn is_horizontal_whitespace(character: char) -> bool {
        matches!(character, ' ' | '\t')
    }

    pub(super) const fn is_newline(character: char) -> bool {
        matches!(character, '\n' | '\r')
    }

    pub(super) fn is_identifier_start(character: char) -> bool {
        character == '_' || unicode_ident::is_xid_start(character)
    }

    pub(super) fn is_identifier_continue(character: char) -> bool {
        character == '_' || unicode_ident::is_xid_continue(character)
    }
}
