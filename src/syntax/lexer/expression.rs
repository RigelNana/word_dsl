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
                    self.mode = self.expression_return_mode;
                }
            }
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
            '.' if self.source[start..].starts_with("..=") => {
                self.cursor += 3;
                self.push_range(SyntaxKind::RangeInclusive, start);
            }
            '.' => self.push_character(SyntaxKind::Dot, start, character),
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
                self.push_range(
                    Self::expression_identifier_kind(&self.source[start..self.cursor]),
                    start,
                );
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
            '?' if self.source[start..].starts_with("??") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::Coalesce, start);
            }
            '?' if self.source[start..].starts_with("?.") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::OptionalDot, start);
            }
            ',' => self.push_character(SyntaxKind::Comma, start, character),
            '.' => self.push_character(SyntaxKind::Dot, start, character),
            '-' => self.push_character(SyntaxKind::Minus, start, character),
            '+' => self.push_character(SyntaxKind::Plus, start, character),
            '*' => self.push_character(SyntaxKind::Asterisk, start, character),
            '=' if self.source[start..].starts_with("=>") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::FatArrow, start);
            }
            '=' if self.source[start..].starts_with("==") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::EqEq, start);
            }
            '=' => self.push_character(SyntaxKind::Equals, start, character),
            '!' if self.source[start..].starts_with("!=") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::NotEq, start);
            }
            '!' => self.push_character(SyntaxKind::Bang, start, character),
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
                        "data_store" => SyntaxKind::DataStoreKeyword,
                        "params" => SyntaxKind::ParamsKeyword,
                        "enum" => SyntaxKind::EnumKeyword,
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

    pub(super) fn lex_let_declaration(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => {
                let next_mode = if self.function_expression_depth > 0 {
                    Mode::LetDeclaration
                } else {
                    Mode::LineStart
                };
                self.lex_newline_preserving(next_mode);
            }
            '(' => {
                self.push_character(SyntaxKind::LeftParen, start, character);
                self.function_expression_depth += 1;
            }
            ')' => {
                self.push_character(SyntaxKind::RightParen, start, character);
                self.function_expression_depth = self.function_expression_depth.saturating_sub(1);
            }
            '[' => {
                self.push_character(SyntaxKind::LeftBracket, start, character);
                self.function_expression_depth += 1;
            }
            ']' => {
                self.push_character(SyntaxKind::RightBracket, start, character);
                self.function_expression_depth = self.function_expression_depth.saturating_sub(1);
            }
            '{' => {
                self.push_character(SyntaxKind::LeftBrace, start, character);
                self.function_expression_depth += 1;
            }
            '}' => {
                self.push_character(SyntaxKind::RightBrace, start, character);
                self.function_expression_depth = self.function_expression_depth.saturating_sub(1);
            }
            ',' => self.push_character(SyntaxKind::Comma, start, character),
            ':' => self.push_character(SyntaxKind::Colon, start, character),
            '?' if self.source[start..].starts_with("??") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::Coalesce, start);
            }
            '?' if self.source[start..].starts_with("?.") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::OptionalDot, start);
            }
            '.' if self.source[start..].starts_with("..=") => {
                self.cursor += 3;
                self.push_range(SyntaxKind::RangeInclusive, start);
            }
            '.' => self.push_character(SyntaxKind::Dot, start, character),
            '-' => self.push_character(SyntaxKind::Minus, start, character),
            '+' => self.push_character(SyntaxKind::Plus, start, character),
            '*' => self.push_character(SyntaxKind::Asterisk, start, character),
            '=' if self.source[start..].starts_with("=>") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::FatArrow, start);
            }
            '=' if self.source[start..].starts_with("==") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::EqEq, start);
            }
            '=' => self.push_character(SyntaxKind::Equals, start, character),
            '!' if self.source[start..].starts_with("!=") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::NotEq, start);
            }
            '!' => self.push_character(SyntaxKind::Bang, start, character),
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
                let kind = match &self.source[start..self.cursor] {
                    "let" => SyntaxKind::LetKeyword,
                    text => Self::expression_identifier_kind(text),
                };
                self.push_range(kind, start);
            }
            _ => self.push_character(SyntaxKind::ErrorToken, start, character),
        }
    }
    pub(super) fn lex_for_head(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => self.lex_newline_preserving(Mode::ForHead),
            '{' => self.open_block(start, character, Mode::LineStart),
            '(' => self.push_character(SyntaxKind::LeftParen, start, character),
            ')' => self.push_character(SyntaxKind::RightParen, start, character),
            '[' => self.push_character(SyntaxKind::LeftBracket, start, character),
            ']' => self.push_character(SyntaxKind::RightBracket, start, character),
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
            '.' if self.source[start..].starts_with("..=") => {
                self.cursor += 3;
                self.push_range(SyntaxKind::RangeInclusive, start);
            }
            '.' => self.push_character(SyntaxKind::Dot, start, character),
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
                let kind = Self::expression_identifier_kind(&self.source[start..self.cursor]);
                self.push_range(kind, start);
            }
            _ => self.push_character(SyntaxKind::ErrorToken, start, character),
        }
    }

    pub(super) fn lex_callable_header(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => self.lex_newline_preserving(Mode::CallableHeader),
            '(' => {
                self.push_character(SyntaxKind::LeftParen, start, character);
                self.callable_parenthesis_depth += 1;
            }
            ')' => {
                self.push_character(SyntaxKind::RightParen, start, character);
                self.callable_parenthesis_depth = self.callable_parenthesis_depth.saturating_sub(1);
            }
            '{' if self.callable_kind == Some(CallableKind::Component)
                && self.callable_body_kind == Some(CallableBodyKind::Blocks)
                && self.callable_parenthesis_depth == 0 =>
            {
                self.open_block(start, character, Mode::LineStart);
                self.callable_kind = None;
                self.callable_body_kind = None;
            }
            '[' if self.callable_kind == Some(CallableKind::Component)
                && self.callable_body_kind == Some(CallableBodyKind::Inline)
                && self.callable_parenthesis_depth == 0 =>
            {
                self.push_character(SyntaxKind::LeftBracket, start, character);
                self.bracket_return_modes.push(Mode::LineStart);
                self.mode = Mode::ParagraphText;
                self.callable_kind = None;
                self.callable_body_kind = None;
            }
            '{' => self.push_character(SyntaxKind::LeftBrace, start, character),
            '}' => self.push_character(SyntaxKind::RightBrace, start, character),
            '[' => self.push_character(SyntaxKind::LeftBracket, start, character),
            ']' => self.push_character(SyntaxKind::RightBracket, start, character),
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
            '.' if self.source[start..].starts_with("..=") => {
                self.cursor += 3;
                self.push_range(SyntaxKind::RangeInclusive, start);
            }
            '.' => self.push_character(SyntaxKind::Dot, start, character),
            '-' if self.source[start..].starts_with("->") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::Arrow, start);
            }
            '-' => self.push_character(SyntaxKind::Minus, start, character),
            '+' => self.push_character(SyntaxKind::Plus, start, character),
            '*' => self.push_character(SyntaxKind::Asterisk, start, character),
            '=' if self.source[start..].starts_with("==") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::EqEq, start);
            }
            '=' if self.callable_kind == Some(CallableKind::Function)
                && self.callable_parenthesis_depth == 0 =>
            {
                self.push_character(SyntaxKind::Equals, start, character);
                self.function_expression_depth = 0;
                self.mode = Mode::FunctionExpression;
            }
            '=' => self.push_character(SyntaxKind::Equals, start, character),
            '!' if self.source[start..].starts_with("!=") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::NotEq, start);
            }
            '!' => self.push_character(SyntaxKind::Bang, start, character),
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
                let text = &self.source[start..self.cursor];
                let kind = match text {
                    "fn" if self.callable_kind == Some(CallableKind::Function) => {
                        SyntaxKind::FnKeyword
                    }
                    "component" if self.callable_kind == Some(CallableKind::Component) => {
                        SyntaxKind::ComponentKeyword
                    }
                    "blocks" if self.callable_kind == Some(CallableKind::Component) => {
                        self.callable_body_kind = Some(CallableBodyKind::Blocks);
                        SyntaxKind::BlocksKeyword
                    }
                    "inline" if self.callable_kind == Some(CallableKind::Component) => {
                        self.callable_body_kind = Some(CallableBodyKind::Inline);
                        SyntaxKind::InlineKeyword
                    }
                    text => Self::expression_identifier_kind(text),
                };
                self.push_range(kind, start);
            }
            _ => self.push_character(SyntaxKind::ErrorToken, start, character),
        }
    }

    pub(super) fn lex_function_expression(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => {
                let expression_not_started = self
                    .tokens
                    .iter()
                    .rev()
                    .find(|token| {
                        !matches!(
                            token.kind(),
                            SyntaxKind::Whitespace | SyntaxKind::Newline | SyntaxKind::LineComment
                        )
                    })
                    .is_some_and(|token| token.kind() == SyntaxKind::Equals);
                let keep_expression = expression_not_started
                    || self.function_expression_depth > 0
                    || self.next_line_starts_else();
                let next_mode = if keep_expression {
                    Mode::FunctionExpression
                } else {
                    self.callable_kind = None;
                    Mode::LineStart
                };
                self.lex_newline_preserving(next_mode);
            }
            '(' => {
                self.push_character(SyntaxKind::LeftParen, start, character);
                self.function_expression_depth += 1;
            }
            ')' => {
                self.push_character(SyntaxKind::RightParen, start, character);
                self.function_expression_depth = self.function_expression_depth.saturating_sub(1);
            }
            '[' => {
                self.push_character(SyntaxKind::LeftBracket, start, character);
                self.function_expression_depth += 1;
            }
            ']' => {
                self.push_character(SyntaxKind::RightBracket, start, character);
                self.function_expression_depth = self.function_expression_depth.saturating_sub(1);
            }
            '{' => {
                self.push_character(SyntaxKind::LeftBrace, start, character);
                self.function_expression_depth += 1;
            }
            '}' => {
                self.push_character(SyntaxKind::RightBrace, start, character);
                self.function_expression_depth = self.function_expression_depth.saturating_sub(1);
            }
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
            '.' if self.source[start..].starts_with("..=") => {
                self.cursor += 3;
                self.push_range(SyntaxKind::RangeInclusive, start);
            }
            '.' => self.push_character(SyntaxKind::Dot, start, character),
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
                let kind = Self::expression_identifier_kind(&self.source[start..self.cursor]);
                self.push_range(kind, start);
            }
            _ => self.push_character(SyntaxKind::ErrorToken, start, character),
        }
    }

    pub(super) fn expression_identifier_kind(text: &str) -> SyntaxKind {
        match text {
            "if" => SyntaxKind::IfKeyword,
            "else" => SyntaxKind::ElseKeyword,
            "for" => SyntaxKind::ForKeyword,
            "in" => SyntaxKind::InKeyword,
            "match" => SyntaxKind::MatchKeyword,
            "none" => SyntaxKind::NoneKeyword,
            "_" => SyntaxKind::Underscore,
            _ => SyntaxKind::Identifier,
        }
    }

    fn next_line_starts_else(&self) -> bool {
        let rest = &self.source[self.cursor..];
        let rest = rest
            .strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix('\n'))
            .or_else(|| rest.strip_prefix('\r'))
            .unwrap_or(rest)
            .trim_start_matches(char::is_whitespace);
        rest.strip_prefix("else").is_some_and(|tail| {
            !tail
                .chars()
                .next()
                .is_some_and(Self::is_identifier_continue)
        })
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
