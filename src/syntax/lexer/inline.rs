use super::*;

impl Lexer<'_> {
    pub(super) fn lex_paragraph_text(&mut self) {
        let start = self.cursor;
        if self.source[start..].starts_with(']') {
            self.push_character(SyntaxKind::RightBracket, start, ']');
            self.mode = self.bracket_return_modes.pop().unwrap_or(Mode::SyntaxLine);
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
        } else if self.at_inline_note_shape() {
            self.cursor += "note".len();
            self.push_range(SyntaxKind::NoteKeyword, start);
            self.mode = Mode::NoteHead;
        } else if self.at_inline_bookmark_shape() {
            self.cursor += "[[bookmark".len();
            self.push_range(SyntaxKind::BookmarkKeyword, start);
            self.mode = Mode::BookmarkHead;
        } else if self.at_inline_comment_shape() {
            self.cursor += "[[comment".len();
            self.push_range(SyntaxKind::CommentKeyword, start);
            self.mode = Mode::CommentHead;
        } else if self.at_inline_revision_shape() {
            self.cursor += "[[revision".len();
            self.push_range(SyntaxKind::RevisionKeyword, start);
            self.mode = Mode::RevisionHead;
        } else if self.at_inline_span_shape() {
            self.cursor += "span".len();
            self.push_range(SyntaxKind::SpanKeyword, start);
            self.mode = Mode::SpanHead;
        } else if self.at_inline_content_control_shape() {
            self.cursor += "content_control".len();
            self.push_range(SyntaxKind::ContentControlKeyword, start);
            self.mode = Mode::ContentControlHead;
        } else {
            while self.cursor < self.source.len()
                && !self.source[self.cursor..].starts_with(['*', ']', '_', '^', '~'])
                && !self.source[self.cursor..].starts_with("{{")
                && !self.at_inline_note_shape()
                && !self.at_inline_bookmark_shape()
                && !self.at_inline_comment_shape()
                && !self.at_inline_revision_shape()
                && !self.at_inline_span_shape()
                && !self.at_inline_content_control_shape()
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
                '[' => self.push_character(SyntaxKind::LeftBracket, start, character),
                ']' => self.push_character(SyntaxKind::RightBracket, start, character),
                '{' => self.push_character(SyntaxKind::LeftBrace, start, character),
                '}' => self.push_character(SyntaxKind::RightBrace, start, character),
                ':' => self.push_character(SyntaxKind::Colon, start, character),
                ',' => self.push_character(SyntaxKind::Comma, start, character),
                '?' if self.source[start..].starts_with("??") => {
                    self.cursor += 2;
                    self.push_range(SyntaxKind::Coalesce, start);
                }
                '?' if self.source[start..].starts_with("?.") => {
                    self.cursor += 2;
                    self.push_range(SyntaxKind::OptionalDot, start);
                }
                '-' => self.push_character(SyntaxKind::Minus, start, character),
                '+' => self.push_character(SyntaxKind::Plus, start, character),
                '*' => self.push_character(SyntaxKind::Asterisk, start, character),
                '!' if self.source[start..].starts_with("!=") => {
                    self.cursor += 2;
                    self.push_range(SyntaxKind::NotEq, start);
                }
                '!' => self.push_character(SyntaxKind::Bang, start, character),
                '=' if self.source[start..].starts_with("=>") => {
                    self.cursor += 2;
                    self.push_range(SyntaxKind::FatArrow, start);
                }
                '=' if self.source[start..].starts_with("==") => {
                    self.cursor += 2;
                    self.push_range(SyntaxKind::EqEq, start);
                }
                '&' if self.source[start..].starts_with("&&") => {
                    self.cursor += 2;
                    self.push_range(SyntaxKind::AmpAmp, start);
                }
                '|' if self.source[start..].starts_with("||") => {
                    self.cursor += 2;
                    self.push_range(SyntaxKind::PipePipe, start);
                }
                '<' if self.source[start..].starts_with("<=") => {
                    self.cursor += 2;
                    self.push_range(SyntaxKind::LessEq, start);
                }
                '<' => self.push_character(SyntaxKind::Less, start, character),
                '>' if self.source[start..].starts_with(">=") => {
                    self.cursor += 2;
                    self.push_range(SyntaxKind::GreaterEq, start);
                }
                '>' => self.push_character(SyntaxKind::Greater, start, character),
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
                    let kind = Self::expression_identifier_kind(&self.source[start..self.cursor]);
                    self.push_range(kind, start);
                }
                _ => self.push_character(SyntaxKind::ErrorToken, start, character),
            }
        }
    }

    fn at_inline_note_shape(&self) -> bool {
        self.at_inline_constructor_shape("note")
    }

    fn at_inline_bookmark_shape(&self) -> bool {
        self.source[self.cursor..]
            .strip_prefix("[[")
            .is_some_and(|source| Self::has_complete_shape(source, "bookmark", '('))
    }
    fn at_inline_comment_shape(&self) -> bool {
        self.source[self.cursor..]
            .strip_prefix("[[")
            .is_some_and(|source| Self::has_complete_shape(source, "comment", '('))
    }
    fn at_inline_revision_shape(&self) -> bool {
        self.source[self.cursor..]
            .strip_prefix("[[")
            .is_some_and(|source| Self::has_complete_shape(source, "revision", '('))
    }
    fn at_inline_span_shape(&self) -> bool {
        self.at_inline_constructor_shape("span")
    }

    fn at_inline_content_control_shape(&self) -> bool {
        self.at_inline_constructor_shape("content_control")
    }

    fn at_inline_constructor_shape(&self, keyword: &str) -> bool {
        let preceded_by_identifier = self.source[..self.cursor]
            .chars()
            .next_back()
            .is_some_and(Self::is_identifier_continue);
        !preceded_by_identifier
            && Self::has_complete_shape(&self.source[self.cursor..], keyword, '(')
    }
}
