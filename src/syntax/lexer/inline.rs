use super::*;

impl Lexer<'_> {
    pub(super) fn lex_paragraph_text(&mut self) {
        let start = self.cursor;
        if self.source[start..].starts_with(']') {
            self.push_character(SyntaxKind::RightBracket, start, ']');
            self.mode = Mode::SyntaxLine;
        } else if self.source[start..].starts_with('*') {
            self.push_character(SyntaxKind::Asterisk, start, '*');
        } else if self.source[start..].starts_with('_') {
            self.push_character(SyntaxKind::Underscore, start, '_');
        } else if self.source[start..].starts_with('^') {
            self.push_character(SyntaxKind::Caret, start, '^');
        } else if self.source[start..].starts_with('~') {
            self.push_character(SyntaxKind::Tilde, start, '~');
        } else if self.source[start..].starts_with("{{") {
            self.lex_interpolation(self.source.len());
        } else {
            while self.cursor < self.source.len()
                && !self.source[self.cursor..].starts_with(['*', ']', '_', '^', '~'])
                && !self.source[self.cursor..].starts_with("{{")
            {
                self.advance_character();
            }
            self.push_range(SyntaxKind::Text, start);
        }
    }
    pub(super) fn lex_inline_until(&mut self, end: usize, text_kind: SyntaxKind) {
        while self.cursor < end {
            let start = self.cursor;
            if self.source[start..].starts_with('*') {
                self.push_character(SyntaxKind::Asterisk, start, '*');
            } else if self.source[start..].starts_with('_') {
                self.push_character(SyntaxKind::Underscore, start, '_');
            } else if self.source[start..].starts_with('^') {
                self.push_character(SyntaxKind::Caret, start, '^');
            } else if self.source[start..].starts_with('~') {
                self.push_character(SyntaxKind::Tilde, start, '~');
            } else if self.source[start..].starts_with("{{") {
                self.lex_interpolation(end);
            } else {
                while self.cursor < end
                    && !self.source[self.cursor..].starts_with(['*', '_', '^', '~'])
                    && !self.source[self.cursor..].starts_with("{{")
                {
                    self.advance_character();
                }
                self.push_range(text_kind, start);
            }
        }
    }
    pub(super) fn lex_interpolation(&mut self, end: usize) {
        let start = self.cursor;
        self.cursor += 2;
        self.push_range(SyntaxKind::InterpolationStart, start);
        while self.cursor < end {
            let start = self.cursor;
            if self.source[start..].starts_with("}}") {
                self.cursor += 2;
                self.push_range(SyntaxKind::InterpolationEnd, start);
                return;
            }
            let Some(character) = self.current_character() else {
                return;
            };
            match character {
                '\n' | '\r' => {
                    self.cursor += character.len_utf8();
                    if character == '\r' && self.source[self.cursor..].starts_with('\n') {
                        self.cursor += '\n'.len_utf8();
                    }
                    self.push_range(SyntaxKind::Newline, start);
                }
                '(' => self.push_character(SyntaxKind::LeftParen, start, character),
                ')' => self.push_character(SyntaxKind::RightParen, start, character),
                ':' => self.push_character(SyntaxKind::Colon, start, character),
                ',' => self.push_character(SyntaxKind::Comma, start, character),
                '-' => self.push_character(SyntaxKind::Minus, start, character),
                '.' if self.source[start..].starts_with("..=") => {
                    self.cursor += 3;
                    self.push_range(SyntaxKind::RangeInclusive, start);
                }
                '.' => self.push_character(SyntaxKind::Dot, start, character),
                '\'' | '"' => self.lex_string_literal(character),
                character if Self::is_horizontal_whitespace(character) => {
                    self.advance_character();
                    while self
                        .current_character()
                        .is_some_and(Self::is_horizontal_whitespace)
                    {
                        self.advance_character();
                    }
                    self.push_range(SyntaxKind::Whitespace, start);
                }
                character if character.is_ascii_digit() => self.lex_expression_number(),
                character if Self::is_identifier_start(character) => {
                    self.advance_character();
                    while self
                        .current_character()
                        .is_some_and(Self::is_identifier_continue)
                    {
                        self.advance_character();
                    }
                    self.push_range(SyntaxKind::Identifier, start);
                }
                _ => self.push_character(SyntaxKind::ErrorToken, start, character),
            }
        }
    }
}
