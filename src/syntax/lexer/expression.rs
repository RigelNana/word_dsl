use super::*;

impl Lexer<'_> {
    pub(super) fn lex_expression(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => self.lex_newline_preserving(Mode::Expression),
            '(' => {
                self.push_character(SyntaxKind::LeftParen, start, character);
                self.expression_parenthesis_depth += 1;
            }
            ')' => {
                self.push_character(SyntaxKind::RightParen, start, character);
                self.expression_parenthesis_depth -= 1;
                if self.expression_parenthesis_depth == 0 {
                    self.mode = Mode::SyntaxLine;
                }
            }
            '[' => self.push_character(SyntaxKind::LeftBracket, start, character),
            ']' => self.push_character(SyntaxKind::RightBracket, start, character),
            ':' => self.push_character(SyntaxKind::Colon, start, character),
            ',' => self.push_character(SyntaxKind::Comma, start, character),
            '.' if self.source[start..].starts_with("..=") => {
                self.cursor += 3;
                self.push_range(SyntaxKind::RangeInclusive, start);
            }
            '.' => self.push_character(SyntaxKind::Dot, start, character),
            '-' => self.push_character(SyntaxKind::Minus, start, character),
            '\'' | '"' => self.lex_string_literal(character),
            '#' => self.lex_color_literal(),
            '/' if self.source[start..].starts_with("//") => {
                self.cursor = self.line_end();
                self.push_range(SyntaxKind::LineComment, start);
            }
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
    pub(super) fn lex_declaration(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => self.lex_newline_preserving(Mode::Declaration),
            '{' => {
                self.push_character(SyntaxKind::LeftBrace, start, character);
                self.declaration_brace_depth += 1;
            }
            '}' => {
                self.push_character(SyntaxKind::RightBrace, start, character);
                self.declaration_brace_depth = self.declaration_brace_depth.saturating_sub(1);
                if self.declaration_brace_depth == 0 {
                    self.mode = Mode::SyntaxLine;
                }
            }
            '[' => self.push_character(SyntaxKind::LeftBracket, start, character),
            ']' => self.push_character(SyntaxKind::RightBracket, start, character),
            ':' => self.push_character(SyntaxKind::Colon, start, character),
            '(' => self.push_character(SyntaxKind::LeftParen, start, character),
            ')' => self.push_character(SyntaxKind::RightParen, start, character),
            '#' => self.lex_color_literal(),
            ',' => self.push_character(SyntaxKind::Comma, start, character),
            '.' => self.push_character(SyntaxKind::Dot, start, character),
            '-' => self.push_character(SyntaxKind::Minus, start, character),
            '\'' | '"' => self.lex_string_literal(character),
            '/' if self.source[start..].starts_with("//") => {
                self.cursor = self.line_end();
                self.push_range(SyntaxKind::LineComment, start);
            }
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
                let kind = if self.declaration_brace_depth == 0 {
                    match &self.source[start..self.cursor] {
                        "metadata" => SyntaxKind::MetadataKeyword,
                        "theme" => SyntaxKind::ThemeKeyword,
                        "style" => SyntaxKind::StyleKeyword,
                        _ => SyntaxKind::Identifier,
                    }
                } else {
                    SyntaxKind::Identifier
                };
                self.push_range(kind, start);
            }
            _ => self.push_character(SyntaxKind::ErrorToken, start, character),
        }
    }
    pub(super) fn lex_color_literal(&mut self) {
        let start = self.cursor;
        self.advance_character();
        while self
            .current_character()
            .is_some_and(|character| character.is_ascii_hexdigit())
        {
            self.advance_character();
        }
        self.push_range(SyntaxKind::ColorLiteral, start);
    }
    pub(super) fn lex_expression_number(&mut self) {
        let start = self.cursor;
        while self
            .current_character()
            .is_some_and(|character| character.is_ascii_digit())
        {
            self.advance_character();
        }
        let mut decimal = false;
        if self.source[self.cursor..].starts_with('.')
            && self.source[self.cursor + 1..]
                .chars()
                .next()
                .is_some_and(|character| character.is_ascii_digit())
        {
            decimal = true;
            self.advance_character();
            while self
                .current_character()
                .is_some_and(|character| character.is_ascii_digit())
            {
                self.advance_character();
            }
        }

        let unit_start = self.cursor;
        while self
            .current_character()
            .is_some_and(|character| character.is_ascii_alphabetic())
        {
            self.advance_character();
        }
        if self.source[self.cursor..].starts_with('%') {
            self.advance_character();
        }
        let unit = &self.source[unit_start..self.cursor];
        if matches!(unit, "pt" | "mm" | "cm" | "in" | "%") {
            self.push_range(SyntaxKind::LengthLiteral, start);
        } else {
            self.cursor = unit_start;
            self.push_range(
                if decimal {
                    SyntaxKind::DecimalLiteral
                } else {
                    SyntaxKind::IntegerLiteral
                },
                start,
            );
        }
    }
    pub(super) fn lex_string_literal(&mut self, quote: char) {
        let start = self.cursor;
        self.advance_character();
        let mut escaped = false;
        while let Some(character) = self.current_character() {
            if Self::is_newline(character) {
                self.push_range(SyntaxKind::ErrorToken, start);
                return;
            }
            self.advance_character();
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == quote {
                self.push_range(SyntaxKind::StringLiteral, start);
                return;
            }
        }
        self.push_range(SyntaxKind::ErrorToken, start);
    }
}
