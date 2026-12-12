use super::{CodeFrame, CodeKind, ComponentBodyState, LexFrame, Lexer, MarkupFrame};
use crate::syntax::SyntaxKind;

impl Lexer<'_> {
    pub(super) fn lex_code(&mut self) {
        let Some(LexFrame::Code(mut frame)) = self.frames.pop() else {
            return;
        };
        let Some(character) = self.current_character() else {
            self.frames.push(LexFrame::Code(frame));
            return;
        };
        let start = self.cursor;

        if frame.kind == CodeKind::Preamble
            && frame.at_line_start
            && frame.brace == 0
            && frame.paren == 0
            && frame.bracket == 0
            && self.at_preamble_fence_line()
        {
            self.cursor += 3;
            self.push_range(SyntaxKind::PreambleFence, start);
            let ws_start = self.cursor;
            self.eat_horizontal_whitespace();
            if self.cursor > ws_start {
                self.push_range(SyntaxKind::Whitespace, ws_start);
            }
            if self.current_character().is_some_and(Self::is_newline) {
                self.lex_newline_token();
            }
            return;
        }

        if Self::is_newline(character) {
            self.lex_newline_token();
            frame.at_line_start = true;
            self.frames.push(LexFrame::Code(frame));
            return;
        }

        if Self::is_horizontal_whitespace(character) {
            self.eat_horizontal_whitespace();
            self.push_range(SyntaxKind::Whitespace, start);
            self.frames.push(LexFrame::Code(frame));
            return;
        }

        frame.at_line_start = false;

        match character {
            '/' if self.source[start..].starts_with("//") => {
                self.cursor = self.line_end();
                self.push_range(SyntaxKind::LineComment, start);
                self.frames.push(LexFrame::Code(frame));
            }
            '(' => {
                self.push_character(SyntaxKind::LeftParen, start, character);
                frame.paren += 1;
                self.frames.push(LexFrame::Code(frame));
            }
            ')' => {
                self.push_character(SyntaxKind::RightParen, start, character);
                if frame.kind == CodeKind::Paren && frame.paren <= 1 {
                    return;
                }
                frame.paren = frame.paren.saturating_sub(1);
                self.frames.push(LexFrame::Code(frame));
            }
            '[' => {
                self.push_character(SyntaxKind::LeftBracket, start, character);
                if frame.kind == CodeKind::Preamble
                    && frame.component_body == ComponentBodyState::ExpectInlineBracket
                {
                    frame.component_body = ComponentBodyState::None;
                    self.frames.push(LexFrame::Code(frame));
                    self.frames
                        .push(LexFrame::Markup(MarkupFrame::bracket_inline(false)));
                    return;
                }
                frame.bracket += 1;
                self.frames.push(LexFrame::Code(frame));
            }
            ']' => {
                self.push_character(SyntaxKind::RightBracket, start, character);
                frame.bracket = frame.bracket.saturating_sub(1);
                self.frames.push(LexFrame::Code(frame));
            }
            '{' => {
                self.push_character(SyntaxKind::LeftBrace, start, character);
                if let CodeKind::ControlHead { is_match } = frame.kind
                    && frame.brace == 0
                    && frame.paren == 0
                    && frame.bracket == 0
                {
                    if is_match {
                        self.frames.push(LexFrame::MatchBody);
                    } else {
                        self.frames.push(LexFrame::Markup(MarkupFrame::block(true)));
                    }
                    return;
                }
                if frame.kind == CodeKind::Preamble
                    && frame.component_body == ComponentBodyState::ExpectBlocksBrace
                {
                    frame.component_body = ComponentBodyState::None;
                    self.frames.push(LexFrame::Code(frame));
                    self.frames
                        .push(LexFrame::Markup(MarkupFrame::block(false)));
                    return;
                }
                frame.brace += 1;
                self.frames.push(LexFrame::Code(frame));
            }
            '}' => {
                self.push_character(SyntaxKind::RightBrace, start, character);
                if frame.kind == CodeKind::InterpBrace && frame.brace <= 1 {
                    return;
                }
                frame.brace = frame.brace.saturating_sub(1);
                self.frames.push(LexFrame::Code(frame));
            }
            ':' => {
                self.push_character(SyntaxKind::Colon, start, character);
                self.frames.push(LexFrame::Code(frame));
            }
            ',' => {
                self.push_character(SyntaxKind::Comma, start, character);
                self.frames.push(LexFrame::Code(frame));
            }
            '?' if self.source[start..].starts_with("??") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::Coalesce, start);
                self.frames.push(LexFrame::Code(frame));
            }
            '?' if self.source[start..].starts_with("?.") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::OptionalDot, start);
                self.frames.push(LexFrame::Code(frame));
            }
            '.' if self.source[start..].starts_with("..=") => {
                self.cursor += 3;
                self.push_range(SyntaxKind::RangeInclusive, start);
                self.frames.push(LexFrame::Code(frame));
            }
            '.' => {
                self.push_character(SyntaxKind::Dot, start, character);
                self.frames.push(LexFrame::Code(frame));
            }
            '-' if self.source[start..].starts_with("->") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::Arrow, start);
                if frame.kind == CodeKind::Preamble
                    && frame.component_body == ComponentBodyState::SeenComponent
                    && frame.paren == 0
                    && frame.brace == 0
                    && frame.bracket == 0
                {
                    frame.component_body = ComponentBodyState::SeenArrow;
                }
                self.frames.push(LexFrame::Code(frame));
            }
            '-' => {
                self.push_character(SyntaxKind::Minus, start, character);
                self.frames.push(LexFrame::Code(frame));
            }
            '+' => {
                self.push_character(SyntaxKind::Plus, start, character);
                self.frames.push(LexFrame::Code(frame));
            }
            '*' => {
                self.push_character(SyntaxKind::Asterisk, start, character);
                self.frames.push(LexFrame::Code(frame));
            }
            '=' if self.source[start..].starts_with("=>") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::FatArrow, start);
                self.frames.push(LexFrame::Code(frame));
            }
            '=' if self.source[start..].starts_with("==") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::EqEq, start);
                self.frames.push(LexFrame::Code(frame));
            }
            '=' => {
                self.push_character(SyntaxKind::Equals, start, character);
                if frame.kind == CodeKind::Preamble
                    && frame.brace == 0
                    && frame.paren == 0
                    && frame.bracket == 0
                {
                    frame.component_body = ComponentBodyState::None;
                }
                self.frames.push(LexFrame::Code(frame));
            }
            '!' if self.source[start..].starts_with("!=") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::NotEq, start);
                self.frames.push(LexFrame::Code(frame));
            }
            '!' => {
                self.push_character(SyntaxKind::Bang, start, character);
                self.frames.push(LexFrame::Code(frame));
            }
            '&' if self.source[start..].starts_with("&&") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::AmpAmp, start);
                self.frames.push(LexFrame::Code(frame));
            }
            '|' if self.source[start..].starts_with("||") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::PipePipe, start);
                self.frames.push(LexFrame::Code(frame));
            }
            '<' if self.source[start..].starts_with("<=") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::LessEq, start);
                self.frames.push(LexFrame::Code(frame));
            }
            '<' => {
                self.push_character(SyntaxKind::Less, start, character);
                self.frames.push(LexFrame::Code(frame));
            }
            '>' if self.source[start..].starts_with(">=") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::GreaterEq, start);
                self.frames.push(LexFrame::Code(frame));
            }
            '>' => {
                self.push_character(SyntaxKind::Greater, start, character);
                self.frames.push(LexFrame::Code(frame));
            }
            '\'' | '"' => {
                self.lex_string_literal(character);
                self.frames.push(LexFrame::Code(frame));
            }
            '#' => {
                self.lex_color_literal();
                self.frames.push(LexFrame::Code(frame));
            }
            character if character.is_ascii_digit() => {
                self.lex_code_number();
                self.frames.push(LexFrame::Code(frame));
            }
            character if Self::is_identifier_start(character) => {
                self.advance_character();
                while self
                    .current_character()
                    .is_some_and(Self::is_identifier_continue)
                {
                    self.advance_character();
                }
                let text = &self.source[start..self.cursor];
                let kind = Self::classify_code_identifier(text, &mut frame);
                self.push_range(kind, start);
                self.frames.push(LexFrame::Code(frame));
            }
            _ => {
                self.push_character(SyntaxKind::ErrorToken, start, character);
                self.frames.push(LexFrame::Code(frame));
            }
        }
    }

    pub(super) fn lex_match_body(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => self.lex_newline_token(),
            character if Self::is_horizontal_whitespace(character) => {
                self.eat_horizontal_whitespace();
                self.push_range(SyntaxKind::Whitespace, start);
            }
            '/' if self.source[start..].starts_with("//") => {
                self.cursor = self.line_end();
                self.push_range(SyntaxKind::LineComment, start);
            }
            '{' => {
                self.push_character(SyntaxKind::LeftBrace, start, character);
                self.frames
                    .push(LexFrame::Markup(MarkupFrame::block(false)));
            }
            '}' => {
                self.push_character(SyntaxKind::RightBrace, start, character);
                self.frames.pop();
                self.reset_enclosing_markup_line_start();
            }
            '=' if self.source[start..].starts_with("=>") => {
                self.cursor += 2;
                self.push_range(SyntaxKind::FatArrow, start);
            }
            ',' => self.push_character(SyntaxKind::Comma, start, character),
            '.' => self.push_character(SyntaxKind::Dot, start, character),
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
                    "_" => SyntaxKind::Underscore,
                    "none" => SyntaxKind::NoneKeyword,
                    _ => SyntaxKind::Identifier,
                };
                self.push_range(kind, start);
            }
            _ => self.push_character(SyntaxKind::ErrorToken, start, character),
        }
    }

    fn classify_code_identifier(text: &str, frame: &mut CodeFrame) -> SyntaxKind {
        let at_preamble_top = frame.kind == CodeKind::Preamble
            && frame.brace == 0
            && frame.paren == 0
            && frame.bracket == 0;
        if at_preamble_top {
            match (frame.component_body, text) {
                (ComponentBodyState::SeenArrow, "blocks") => {
                    frame.component_body = ComponentBodyState::ExpectBlocksBrace;
                    return SyntaxKind::BlocksKeyword;
                }
                (ComponentBodyState::SeenArrow, "inline") => {
                    frame.component_body = ComponentBodyState::ExpectInlineBracket;
                    return SyntaxKind::InlineKeyword;
                }
                (_, "component") => {
                    frame.component_body = ComponentBodyState::SeenComponent;
                    return SyntaxKind::Identifier;
                }
                (
                    _,
                    "metadata" | "theme" | "style" | "data_store" | "params" | "enum" | "let"
                    | "fn",
                ) => {
                    frame.component_body = ComponentBodyState::None;
                    return SyntaxKind::Identifier;
                }
                _ => {}
            }
        }
        match text {
            "_" => SyntaxKind::Underscore,
            "if" => SyntaxKind::IfKeyword,
            "else" => SyntaxKind::ElseKeyword,
            "for" => SyntaxKind::ForKeyword,
            "in" => SyntaxKind::InKeyword,
            "match" => SyntaxKind::MatchKeyword,
            "none" => SyntaxKind::NoneKeyword,
            _ => SyntaxKind::Identifier,
        }
    }

    fn at_preamble_fence_line(&self) -> bool {
        let line_end = self.line_end();
        self.source[self.cursor..line_end].trim_end_matches(Self::is_horizontal_whitespace) == "---"
    }

    fn lex_color_literal(&mut self) {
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

    fn lex_code_number(&mut self) {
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
