use text_size::{TextRange, TextSize};

mod expression;
mod inline;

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
enum CallableKind {
    Function,
    Component,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CallableBodyKind {
    Blocks,
    Inline,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    LineStart,
    SyntaxLine,
    Expression,
    Declaration,
    LetDeclaration,
    ForHead,
    CallableHeader,
    FunctionExpression,
    ParagraphText,
    NoteHead,
    BookmarkHead,
    CommentHead,
    RevisionHead,
    SpanHead,
    ContentControlHead,
}

pub(super) struct Lexer<'source> {
    source: &'source str,
    cursor: usize,
    mode: Mode,
    expression_parenthesis_depth: u32,
    expression_return_mode: Mode,
    declaration_brace_depth: u32,
    callable_kind: Option<CallableKind>,
    callable_body_kind: Option<CallableBodyKind>,
    callable_parenthesis_depth: u32,
    function_expression_depth: u32,
    block_return_modes: Vec<Mode>,
    bracket_return_modes: Vec<Mode>,
    tokens: Vec<Token>,
}

impl<'source> Lexer<'source> {
    pub(super) fn new(source: &'source str) -> Self {
        Self {
            source,
            cursor: 0,
            mode: Mode::LineStart,
            expression_parenthesis_depth: 0,
            expression_return_mode: Mode::SyntaxLine,
            declaration_brace_depth: 0,
            callable_kind: None,
            callable_body_kind: None,
            callable_parenthesis_depth: 0,
            function_expression_depth: 0,
            block_return_modes: Vec::new(),
            bracket_return_modes: Vec::new(),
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
                Mode::LetDeclaration => self.lex_let_declaration(),
                Mode::ForHead => self.lex_for_head(),
                Mode::CallableHeader => self.lex_callable_header(),
                Mode::FunctionExpression => self.lex_function_expression(),
                Mode::ParagraphText => self.lex_paragraph_text(),
                Mode::NoteHead => self.lex_note_head(),
                Mode::BookmarkHead => self.lex_bookmark_head(),
                Mode::CommentHead => self.lex_comment_head(),
                Mode::RevisionHead => self.lex_revision_head(),
                Mode::SpanHead => self.lex_span_head(),
                Mode::ContentControlHead => self.lex_content_control_head(),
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
            || Self::has_complete_shape(content, "params", '{')
            || Self::has_enum_declaration_shape(content)
            || Self::has_style_declaration_shape(content)
            || Self::has_data_store_declaration_shape(content)
        {
            self.mode = Mode::Declaration;
            self.lex_declaration();
        } else if Self::has_keyword_shape(content, "let") {
            self.function_expression_depth = 0;
            self.mode = Mode::LetDeclaration;
            self.lex_let_declaration();
        } else if let Some(kind) = Self::callable_declaration_kind(content) {
            self.callable_kind = Some(kind);
            self.callable_body_kind = None;
            self.mode = Mode::CallableHeader;
        } else if Self::has_for_shape(content)
            || Self::has_match_shape(content)
            || Self::has_match_arm_shape(content)
        {
            self.mode = Mode::ForHead;
            self.lex_for_head();
        } else if Self::has_keyword_shape(content, "if")
            || Self::has_complete_shape(content, "else", '{')
            || Self::has_complete_shape(content, "word.toc", '(')
            || Self::has_complete_shape(content, "document", '{')
            || Self::has_complete_shape(content, "section", '(')
            || Self::has_complete_shape(content, "section", '{')
            || Self::has_complete_shape(content, "header", '(')
            || Self::has_complete_shape(content, "header", '{')
            || Self::has_complete_shape(content, "footer", '(')
            || Self::has_complete_shape(content, "paragraph", '[')
            || Self::has_complete_shape(content, "paragraph", '(')
            || Self::has_complete_shape(content, "heading", '(')
            || Self::has_complete_shape(content, "list", '(')
            || Self::has_complete_shape(content, "item", '[')
            || Self::has_complete_shape(content, "table", '(')
            || Self::has_complete_shape(content, "image", '(')
            || Self::has_complete_shape(content, "textbox", '(')
            || Self::has_complete_shape(content, "content_control", '(')
            || Self::has_complete_shape(content, "row", '(')
            || Self::has_complete_shape(content, "row", '{')
            || Self::has_complete_shape(content, "cell", '(')
            || Self::has_complete_shape(content, "cell", '[')
            || Self::has_complete_shape(content, "cell", '{')
            || Self::has_block_call_shape(content)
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
            '{' => self.open_block(start, character, Mode::LineStart),
            '}' => self.close_block(start, character),
            '[' => {
                self.push_character(SyntaxKind::LeftBracket, start, character);
                self.bracket_return_modes.push(Mode::SyntaxLine);
                self.mode = Mode::ParagraphText;
            }
            ']' => self.push_character(SyntaxKind::RightBracket, start, character),
            '(' => self.open_expression(start, character, Mode::SyntaxLine),
            ')' => self.push_character(SyntaxKind::RightParen, start, character),
            ':' => self.push_character(SyntaxKind::Colon, start, character),
            ',' => self.push_character(SyntaxKind::Comma, start, character),
            '.' => self.push_character(SyntaxKind::Dot, start, character),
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
            '+' => self.push_character(SyntaxKind::Plus, start, character),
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
                let text = &self.source[start..self.cursor];
                let remainder = &self.source[start..self.line_end()];
                let kind = match text {
                    "document" if Self::has_complete_shape(remainder, "document", '{') => {
                        SyntaxKind::DocumentKeyword
                    }
                    "section"
                        if Self::has_complete_shape(remainder, "section", '(')
                            || Self::has_complete_shape(remainder, "section", '{') =>
                    {
                        SyntaxKind::SectionKeyword
                    }
                    "header"
                        if Self::has_complete_shape(remainder, "header", '(')
                            || Self::has_complete_shape(remainder, "header", '{') =>
                    {
                        SyntaxKind::HeaderKeyword
                    }
                    "footer" if Self::has_complete_shape(remainder, "footer", '(') => {
                        SyntaxKind::FooterKeyword
                    }
                    "paragraph"
                        if Self::has_complete_shape(remainder, "paragraph", '[')
                            || Self::has_complete_shape(remainder, "paragraph", '(') =>
                    {
                        SyntaxKind::ParagraphKeyword
                    }
                    "heading" if Self::has_complete_shape(remainder, "heading", '(') => {
                        SyntaxKind::HeadingKeyword
                    }
                    "list" if Self::has_complete_shape(remainder, "list", '(') => {
                        SyntaxKind::ListKeyword
                    }
                    "item" if Self::has_complete_shape(remainder, "item", '[') => {
                        SyntaxKind::ItemKeyword
                    }
                    "table" if Self::has_complete_shape(remainder, "table", '(') => {
                        SyntaxKind::TableKeyword
                    }
                    "image" if Self::has_complete_shape(remainder, "image", '(') => {
                        SyntaxKind::ImageKeyword
                    }
                    "textbox" if Self::has_complete_shape(remainder, "textbox", '(') => {
                        SyntaxKind::TextboxKeyword
                    }
                    "content_control"
                        if Self::has_complete_shape(remainder, "content_control", '(') =>
                    {
                        SyntaxKind::ContentControlKeyword
                    }
                    "if" if Self::has_keyword_shape(remainder, "if") => SyntaxKind::IfKeyword,
                    "else" if Self::has_complete_shape(remainder, "else", '{') => {
                        SyntaxKind::ElseKeyword
                    }
                    "row"
                        if Self::has_complete_shape(remainder, "row", '(')
                            || Self::has_complete_shape(remainder, "row", '{') =>
                    {
                        SyntaxKind::RowKeyword
                    }
                    "cell"
                        if Self::has_complete_shape(remainder, "cell", '(')
                            || Self::has_complete_shape(remainder, "cell", '[')
                            || Self::has_complete_shape(remainder, "cell", '{') =>
                    {
                        SyntaxKind::CellKeyword
                    }
                    _ => Self::expression_identifier_kind(text),
                };
                self.push_range(kind, start);
            }
            _ => self.push_character(SyntaxKind::ErrorToken, start, character),
        }
    }

    fn lex_note_head(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => self.lex_newline_preserving(Mode::NoteHead),
            '(' => self.open_expression(start, character, Mode::NoteHead),
            '{' => self.open_block(start, character, Mode::ParagraphText),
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
            _ => self.push_character(SyntaxKind::ErrorToken, start, character),
        }
    }
    fn lex_bookmark_head(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => self.lex_newline_preserving(Mode::BookmarkHead),
            '(' => self.open_expression(start, character, Mode::BookmarkHead),
            '[' => {
                self.push_character(SyntaxKind::LeftBracket, start, character);
                self.bracket_return_modes.push(Mode::BookmarkHead);
                self.mode = Mode::ParagraphText;
            }
            ']' => {
                self.push_character(SyntaxKind::RightBracket, start, character);
                self.mode = Mode::ParagraphText;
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
            _ => self.push_character(SyntaxKind::ErrorToken, start, character),
        }
    }
    fn lex_comment_head(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => self.lex_newline_preserving(Mode::CommentHead),
            '(' => self.open_expression(start, character, Mode::CommentHead),
            '[' => {
                self.push_character(SyntaxKind::LeftBracket, start, character);
                self.bracket_return_modes.push(Mode::CommentHead);
                self.mode = Mode::ParagraphText;
            }
            '{' => self.open_block(start, character, Mode::CommentHead),
            ']' => {
                self.push_character(SyntaxKind::RightBracket, start, character);
                self.mode = Mode::ParagraphText;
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
            _ => self.push_character(SyntaxKind::ErrorToken, start, character),
        }
    }
    fn lex_revision_head(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => self.lex_newline_preserving(Mode::RevisionHead),
            '(' => self.open_expression(start, character, Mode::RevisionHead),
            '[' => {
                self.push_character(SyntaxKind::LeftBracket, start, character);
                self.bracket_return_modes.push(Mode::RevisionHead);
                self.mode = Mode::ParagraphText;
            }
            ']' => {
                self.push_character(SyntaxKind::RightBracket, start, character);
                self.mode = Mode::ParagraphText;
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
            _ => self.push_character(SyntaxKind::ErrorToken, start, character),
        }
    }

    fn lex_span_head(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => self.lex_newline_preserving(Mode::SpanHead),
            '(' => self.open_expression(start, character, Mode::SpanHead),
            '[' => {
                self.push_character(SyntaxKind::LeftBracket, start, character);
                self.bracket_return_modes.push(Mode::SpanHead);
                self.mode = Mode::ParagraphText;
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
            // After the span body closes, any other character resumes the
            // enclosing paragraph text without being consumed here.
            _ => self.mode = Mode::ParagraphText,
        }
    }

    fn lex_content_control_head(&mut self) {
        let Some(character) = self.current_character() else {
            return;
        };
        let start = self.cursor;
        match character {
            '\n' | '\r' => self.lex_newline_preserving(Mode::ContentControlHead),
            '(' => self.open_expression(start, character, Mode::ContentControlHead),
            '[' => {
                self.push_character(SyntaxKind::LeftBracket, start, character);
                self.bracket_return_modes.push(Mode::ContentControlHead);
                self.mode = Mode::ParagraphText;
            }
            // After the content-control body closes, any other character resumes
            // the enclosing paragraph text without being consumed here.
            _ => self.mode = Mode::ParagraphText,
        }
    }

    fn open_expression(&mut self, start: usize, character: char, return_mode: Mode) {
        self.push_character(SyntaxKind::LeftParen, start, character);
        self.expression_parenthesis_depth = 1;
        self.expression_return_mode = return_mode;
        self.mode = Mode::Expression;
    }

    fn open_block(&mut self, start: usize, character: char, return_mode: Mode) {
        self.push_character(SyntaxKind::LeftBrace, start, character);
        self.block_return_modes.push(return_mode);
        self.mode = Mode::LineStart;
    }

    fn close_block(&mut self, start: usize, character: char) {
        self.push_character(SyntaxKind::RightBrace, start, character);
        self.mode = self.block_return_modes.pop().unwrap_or(Mode::SyntaxLine);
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
    fn has_for_shape(line: &str) -> bool {
        let Some(rest) = line.strip_prefix("for") else {
            return false;
        };
        if rest
            .chars()
            .next()
            .is_some_and(Self::is_identifier_continue)
        {
            return false;
        }
        let Some((head, _)) = rest.split_once('{') else {
            return false;
        };
        let mut words = head.split_whitespace();
        words.next().is_some()
            && words.next().is_some_and(|keyword| keyword == "in")
            && words.next().is_some()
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
    fn has_data_store_declaration_shape(line: &str) -> bool {
        let Some(rest) = line.strip_prefix("data_store") else {
            return false;
        };
        !rest
            .chars()
            .next()
            .is_some_and(Self::is_identifier_continue)
            && rest.contains('{')
    }
    fn has_enum_declaration_shape(line: &str) -> bool {
        let Some(rest) = line.strip_prefix("enum") else {
            return false;
        };
        if rest
            .chars()
            .next()
            .is_some_and(Self::is_identifier_continue)
        {
            return false;
        }
        let Some((name, _)) = rest.split_once('{') else {
            return false;
        };
        let name = name.trim();
        let mut characters = name.chars();
        characters.next().is_some_and(Self::is_identifier_start)
            && characters.all(Self::is_identifier_continue)
    }

    fn has_match_shape(line: &str) -> bool {
        let Some(rest) = line.strip_prefix("match") else {
            return false;
        };
        if rest
            .chars()
            .next()
            .is_some_and(Self::is_identifier_continue)
        {
            return false;
        }
        rest.split_once('{')
            .is_some_and(|(scrutinee, _)| !scrutinee.trim().is_empty())
    }

    fn has_match_arm_shape(line: &str) -> bool {
        let Some((pattern, body)) = line.split_once("=>") else {
            return false;
        };
        !pattern.trim().is_empty() && body.trim_start().starts_with('{')
    }

    fn callable_declaration_kind(line: &str) -> Option<CallableKind> {
        let (keyword, kind) = if line.starts_with("fn") {
            ("fn", CallableKind::Function)
        } else if line.starts_with("component") {
            ("component", CallableKind::Component)
        } else {
            return None;
        };
        let rest = line.strip_prefix(keyword)?;
        if rest
            .chars()
            .next()
            .is_some_and(Self::is_identifier_continue)
        {
            return None;
        }
        let rest = rest.trim_start_matches(Self::is_horizontal_whitespace);
        let name_width = rest
            .char_indices()
            .take_while(|(index, character)| {
                if *index == 0 {
                    Self::is_identifier_start(*character)
                } else {
                    Self::is_identifier_continue(*character)
                }
            })
            .map(|(index, character)| index + character.len_utf8())
            .last()?;
        let rest = rest[name_width..].trim_start_matches(Self::is_horizontal_whitespace);
        (rest.starts_with('(') && rest.contains("->")).then_some(kind)
    }

    fn has_block_call_shape(line: &str) -> bool {
        let Some(first) = line.chars().next() else {
            return false;
        };
        if !Self::is_identifier_start(first) {
            return false;
        }
        let mut name_end = first.len_utf8();
        for character in line[name_end..].chars() {
            if !Self::is_identifier_continue(character) {
                break;
            }
            name_end += character.len_utf8();
        }
        let rest = line[name_end..].trim_start_matches(Self::is_horizontal_whitespace);
        if !rest.starts_with('(') {
            return false;
        }
        let mut depth = 0_u32;
        let mut quote = None;
        let mut escaped = false;
        for (index, character) in rest.char_indices() {
            if let Some(active_quote) = quote {
                if escaped {
                    escaped = false;
                } else if character == '\\' {
                    escaped = true;
                } else if character == active_quote {
                    quote = None;
                }
                continue;
            }
            match character {
                '\'' | '"' => quote = Some(character),
                '(' => depth += 1,
                ')' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        let tail = rest[index + character.len_utf8()..]
                            .trim_start_matches(Self::is_horizontal_whitespace);
                        return tail.is_empty() || tail.starts_with("//");
                    }
                }
                _ => {}
            }
        }
        false
    }
    fn has_keyword_shape(line: &str, keyword: &str) -> bool {
        line.strip_prefix(keyword).is_some_and(|rest| {
            !rest
                .chars()
                .next()
                .is_some_and(Self::is_identifier_continue)
        })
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
