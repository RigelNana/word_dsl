use text_size::{TextRange, TextSize};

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
enum Mode {
    LineStart,
    SyntaxLine,
    Expression,
    Declaration,
    ParagraphText,
}

pub(super) struct Lexer<'source> {
    source: &'source str,
    cursor: usize,
    mode: Mode,
    expression_parenthesis_depth: u32,
    declaration_brace_depth: u32,
    tokens: Vec<Token>,
}

impl<'source> Lexer<'source> {
    pub(super) fn new(source: &'source str) -> Self {
        Self {
            source,
            cursor: 0,
            mode: Mode::LineStart,
            expression_parenthesis_depth: 0,
            declaration_brace_depth: 0,
            tokens: Vec::new(),
        }
    }

    pub(super) fn lex(mut self) -> Vec<Token> {
        while self.cursor < self.source.len() {
            match self.mode {
                Mode::LineStart => self.lex_line_start(),
                Mode::SyntaxLine => self.lex_syntax_line(),
                Mode::Expression => self.lex_expression(),
                Mode::Declaration => self.lex_declaration(),
                Mode::ParagraphText => self.lex_paragraph_text(),
            }
        }
        self.tokens
    }

    fn lex_line_start(&mut self) {
        if self.current_character().is_some_and(Self::is_newline) {
            self.lex_newline();
            return;
        }

        let line_end = self.line_end();
        let whitespace_start = self.cursor;
        while self.cursor < line_end
            && self
                .current_character()
                .is_some_and(Self::is_horizontal_whitespace)
        {
            self.advance_character();
        }
        if self.cursor > whitespace_start {
            self.push_range(SyntaxKind::Whitespace, whitespace_start);
        }
        if self.cursor == line_end {
            return;
        }

        let content_start = self.cursor;
        let content = &self.source[content_start..line_end];
        if content.starts_with("//") {
            self.cursor = line_end;
            self.push_range(SyntaxKind::LineComment, content_start);
        } else if content.starts_with('\\') {
            self.cursor += '\\'.len_utf8();
            self.push_range(SyntaxKind::Escape, content_start);
            self.lex_inline_until(line_end, SyntaxKind::ProseText);
        } else if content.starts_with("- ")
            || content
                .strip_prefix('-')
                .and_then(|rest| rest.chars().next())
                .is_some_and(Self::is_horizontal_whitespace)
        {
            self.cursor += '-'.len_utf8();
            self.push_range(SyntaxKind::UnorderedListMarker, content_start);
            let whitespace_start = self.cursor;
            while self.cursor < line_end
                && self
                    .current_character()
                    .is_some_and(Self::is_horizontal_whitespace)
            {
                self.advance_character();
            }
            self.push_range(SyntaxKind::Whitespace, whitespace_start);
            self.lex_inline_until(line_end, SyntaxKind::ProseText);
        } else if let Some(marker_width) = Self::ordered_list_marker_width(content) {
            self.cursor += marker_width;
            self.push_range(SyntaxKind::IntegerLiteral, content_start);
            let dot_start = self.cursor;
            self.cursor += '.'.len_utf8();
            self.push_range(SyntaxKind::Dot, dot_start);
            let whitespace_start = self.cursor;
            while self.cursor < line_end
                && self
                    .current_character()
                    .is_some_and(Self::is_horizontal_whitespace)
            {
                self.advance_character();
            }
            self.push_range(SyntaxKind::Whitespace, whitespace_start);
            self.lex_inline_until(line_end, SyntaxKind::ProseText);
        } else if let Some(marker_width) = Self::heading_marker_width(content) {
            self.cursor += marker_width;
            self.push_range(SyntaxKind::HeadingMarker, content_start);
            let whitespace_start = self.cursor;
            while self.cursor < line_end
                && self
                    .current_character()
                    .is_some_and(Self::is_horizontal_whitespace)
            {
                self.advance_character();
            }
            self.push_range(SyntaxKind::Whitespace, whitespace_start);
            self.lex_inline_until(line_end, SyntaxKind::ProseText);
        } else if Self::has_complete_shape(content, "metadata", '{')
            || Self::has_complete_shape(content, "theme", '{')
            || Self::has_style_declaration_shape(content)
        {
            self.mode = Mode::Declaration;
            self.lex_declaration();
        } else if Self::has_complete_shape(content, "word.toc", '(')
            || Self::has_complete_shape(content, "document", '{')
            || Self::has_complete_shape(content, "section", '(')
            || Self::has_complete_shape(content, "section", '{')
            || Self::has_complete_shape(content, "paragraph", '[')
            || Self::has_complete_shape(content, "paragraph", '(')
            || Self::has_complete_shape(content, "heading", '(')
            || Self::has_complete_shape(content, "list", '(')
            || Self::has_complete_shape(content, "item", '[')
            || Self::has_complete_shape(content, "table", '(')
            || Self::has_complete_shape(content, "image", '(')
            || content.starts_with('}')
        {
            self.mode = Mode::SyntaxLine;
            self.lex_syntax_line();
        } else {
            self.lex_inline_until(line_end, SyntaxKind::ProseText);
        }
    }

    fn lex_syntax_line(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => self.lex_newline(),
            '{' => self.push_character(SyntaxKind::LeftBrace, start, character),
            '}' => self.push_character(SyntaxKind::RightBrace, start, character),
            '[' => {
                self.push_character(SyntaxKind::LeftBracket, start, character);
                self.mode = Mode::ParagraphText;
            }
            ']' => self.push_character(SyntaxKind::RightBracket, start, character),
            '(' => {
                self.push_character(SyntaxKind::LeftParen, start, character);
                self.expression_parenthesis_depth = 1;
                self.mode = Mode::Expression;
            }
            ')' => self.push_character(SyntaxKind::RightParen, start, character),
            ':' => self.push_character(SyntaxKind::Colon, start, character),
            ',' => self.push_character(SyntaxKind::Comma, start, character),
            '.' => self.push_character(SyntaxKind::Dot, start, character),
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
            character if character.is_ascii_digit() => {
                self.advance_character();
                while self
                    .current_character()
                    .is_some_and(|character| character.is_ascii_digit())
                {
                    self.advance_character();
                }
                self.push_range(SyntaxKind::IntegerLiteral, start);
            }
            character if Self::is_identifier_start(character) => {
                self.advance_character();
                while self
                    .current_character()
                    .is_some_and(Self::is_identifier_continue)
                {
                    self.advance_character();
                }
                let kind = match &self.source[start..self.cursor] {
                    "document" => SyntaxKind::DocumentKeyword,
                    "section" => SyntaxKind::SectionKeyword,
                    "paragraph" => SyntaxKind::ParagraphKeyword,
                    "heading" => SyntaxKind::HeadingKeyword,
                    "list" => SyntaxKind::ListKeyword,
                    "item" => SyntaxKind::ItemKeyword,
                    "table" => SyntaxKind::TableKeyword,
                    "image" => SyntaxKind::ImageKeyword,
                    _ => SyntaxKind::Identifier,
                };
                self.push_range(kind, start);
            }
            _ => self.push_character(SyntaxKind::ErrorToken, start, character),
        }
    }

    fn lex_expression(&mut self) {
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

    fn lex_declaration(&mut self) {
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

    fn lex_expression_number(&mut self) {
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

    fn lex_string_literal(&mut self, quote: char) {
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

    fn lex_paragraph_text(&mut self) {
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

    fn lex_inline_until(&mut self, end: usize, text_kind: SyntaxKind) {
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

    fn lex_interpolation(&mut self, end: usize) {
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

    fn lex_newline(&mut self) {
        self.lex_newline_preserving(Mode::LineStart);
    }

    fn lex_newline_preserving(&mut self, next_mode: Mode) {
        let start = self.cursor;
        let Some(character) = self.current_character() else {
            return;
        };
        self.cursor += character.len_utf8();
        if character == '\r' && self.source[self.cursor..].starts_with('\n') {
            self.cursor += '\n'.len_utf8();
        }
        self.push_range(SyntaxKind::Newline, start);
        self.mode = next_mode;
    }

    fn push_character(&mut self, kind: SyntaxKind, start: usize, character: char) {
        self.cursor += character.len_utf8();
        self.push_range(kind, start);
    }

    fn push_range(&mut self, kind: SyntaxKind, start: usize) {
        self.tokens.push(Token {
            kind,
            range: TextRange::new(
                TextSize::new(start as u32),
                TextSize::new(self.cursor as u32),
            ),
        });
    }

    fn advance_character(&mut self) {
        if let Some(character) = self.current_character() {
            self.cursor += character.len_utf8();
        }
    }

    fn current_character(&self) -> Option<char> {
        self.source[self.cursor..].chars().next()
    }

    fn line_end(&self) -> usize {
        self.source[self.cursor..]
            .char_indices()
            .find(|(_, character)| Self::is_newline(*character))
            .map_or(self.source.len(), |(offset, _)| self.cursor + offset)
    }

    fn heading_marker_width(line: &str) -> Option<usize> {
        let width = line.bytes().take_while(|byte| *byte == b'#').count();
        ((1..=6).contains(&width)
            && line[width..]
                .chars()
                .next()
                .is_some_and(Self::is_horizontal_whitespace))
        .then_some(width)
    }

    fn ordered_list_marker_width(line: &str) -> Option<usize> {
        let width = line
            .bytes()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if width == 0 || !line[width..].starts_with('.') {
            return None;
        }
        line[width + 1..]
            .chars()
            .next()
            .is_some_and(Self::is_horizontal_whitespace)
            .then_some(width)
    }

    fn has_complete_shape(line: &str, keyword: &str, delimiter: char) -> bool {
        let Some(rest) = line.strip_prefix(keyword) else {
            return false;
        };
        if rest
            .chars()
            .next()
            .is_some_and(Self::is_identifier_continue)
        {
            return false;
        }
        rest.trim_start_matches(Self::is_horizontal_whitespace)
            .starts_with(delimiter)
    }
    fn has_style_declaration_shape(line: &str) -> bool {
        let Some(rest) = line.strip_prefix("style") else {
            return false;
        };
        !rest
            .chars()
            .next()
            .is_some_and(Self::is_identifier_continue)
            && rest.contains('{')
    }

    const fn is_newline(character: char) -> bool {
        matches!(character, '\n' | '\r')
    }

    fn is_horizontal_whitespace(character: char) -> bool {
        character.is_whitespace() && !Self::is_newline(character)
    }

    fn is_identifier_start(character: char) -> bool {
        character == '_' || unicode_ident::is_xid_start(character)
    }

    fn is_identifier_continue(character: char) -> bool {
        character == '_' || unicode_ident::is_xid_continue(character)
    }
}
