use super::{CodeFrame, DirectiveTail, LexFrame, Lexer, MarkupFrame, MarkupKind};
use crate::syntax::SyntaxKind;

impl DirectiveTail {
    /// Returns `(allow_bracket, allow_brace, exclusive_body, reset_parent_line_start, sdt_mode, math_mode, code_mode)`.
    pub(super) fn spec(path: &str) -> (bool, bool, bool, bool, bool, bool, bool) {
        if path.starts_with("sdt.") {
            return (true, true, true, false, true, false, false);
        }
        match path {
            "p" | "heading" | "caption" => (true, false, false, true, false, false, false),
            "span" | "bookmark" | "ins" | "del" | "link" => {
                (true, false, false, false, false, false, false)
            }
            "math" => (true, true, true, false, false, true, false),
            "code" => (false, true, true, true, false, false, true),
            "document" | "section" | "header" | "footer" | "list" | "table" | "thead" | "row"
            | "textbox" | "else" => (false, true, false, true, false, false, false),
            "footnote" | "endnote" => (false, true, false, false, false, false, false),
            "cell" | "item" => (true, true, true, true, false, false, false),
            "comment" => (true, true, false, false, false, false, false),
            "word.toc" | "word.tof" | "word.tot" | "word.list_of" | "bibliography" => {
                (false, false, false, true, false, false, false)
            }
            "include" | "children" => (false, false, false, true, false, false, false),
            "image" => (false, false, false, false, false, false, false),
            _ => (false, false, false, false, false, false, false),
        }
    }
}

impl Lexer<'_> {
    pub(super) fn lex_markup(&mut self) {
        let Some(LexFrame::Markup(mut frame)) = self.frames.pop() else {
            return;
        };
        let Some(character) = self.current_character() else {
            self.frames.push(LexFrame::Markup(frame));
            return;
        };
        let start = self.cursor;

        if frame.kind == MarkupKind::BracketInline {
            self.lex_bracket_inline(frame, start, character);
            return;
        }

        if frame.at_line_start {
            if Self::is_newline(character) {
                self.lex_newline_token();
                self.frames.push(LexFrame::Markup(frame));
                return;
            }
            if Self::is_horizontal_whitespace(character) {
                self.eat_horizontal_whitespace();
                self.push_range(SyntaxKind::Whitespace, start);
                self.frames.push(LexFrame::Markup(frame));
                return;
            }
            if frame.kind == MarkupKind::Block && character == '}' && frame.nested_depth == 0 {
                self.push_character(SyntaxKind::RightBrace, start, character);
                if frame.reset_parent_line_start {
                    self.reset_enclosing_markup_line_start();
                }
                return;
            }

            let line_end = self.line_end();
            let line = &self.source[start..line_end];
            if line.starts_with("//") {
                self.cursor = line_end;
                self.push_range(SyntaxKind::LineComment, start);
                frame.at_line_start = false;
                self.frames.push(LexFrame::Markup(frame));
                return;
            }
            if character == '\\' {
                self.push_character(SyntaxKind::Escape, start, '\\');
                frame.at_line_start = false;
                if self.cursor < line_end {
                    let escaped_start = self.cursor;
                    self.advance_character();
                    self.push_range(SyntaxKind::ProseText, escaped_start);
                }
                self.frames.push(LexFrame::Markup(frame));
                return;
            }
            if line.starts_with("$$") {
                self.cursor += 2;
                self.push_range(SyntaxKind::DoubleDollar, start);
                self.lex_double_dollar_math_body();
                frame.at_line_start = false;
                self.frames.push(LexFrame::Markup(frame));
                return;
            }
            if let Some(width) = Self::heading_marker_width(line) {
                self.cursor += width;
                self.push_range(SyntaxKind::HeadingMarker, start);
                let ws_start = self.cursor;
                self.eat_horizontal_whitespace();
                self.push_range(SyntaxKind::Whitespace, ws_start);
                frame.at_line_start = false;
                self.frames.push(LexFrame::Markup(frame));
                return;
            }
            if line.starts_with('-')
                && line[1..]
                    .chars()
                    .next()
                    .is_some_and(Self::is_horizontal_whitespace)
            {
                self.push_character(SyntaxKind::UnorderedListMarker, start, '-');
                let ws_start = self.cursor;
                self.eat_horizontal_whitespace();
                self.push_range(SyntaxKind::Whitespace, ws_start);
                frame.at_line_start = false;
                self.frames.push(LexFrame::Markup(frame));
                return;
            }
            if let Some(width) = Self::ordered_list_marker_width(line) {
                self.cursor += width;
                self.push_range(SyntaxKind::IntegerLiteral, start);
                let dot_start = self.cursor;
                self.push_character(SyntaxKind::Dot, dot_start, '.');
                let ws_start = self.cursor;
                self.eat_horizontal_whitespace();
                self.push_range(SyntaxKind::Whitespace, ws_start);
                frame.at_line_start = false;
                self.frames.push(LexFrame::Markup(frame));
                return;
            }

            frame.at_line_start = false;
            if self.at_directive_trigger(false) {
                self.frames.push(LexFrame::Markup(frame));
                self.lex_at_trigger(true);
                return;
            }
        }

        if Self::is_newline(character) {
            self.lex_newline_token();
            frame.at_line_start = true;
            self.frames.push(LexFrame::Markup(frame));
            return;
        }

        if frame.kind == MarkupKind::Block && frame.nested_depth == 0 {
            if character == '}' {
                self.push_character(SyntaxKind::RightBrace, start, character);
                if frame.reset_parent_line_start {
                    self.reset_enclosing_markup_line_start();
                }
                return;
            }
            if Self::is_horizontal_whitespace(character)
                && self.only_horizontal_ws_before_closing_brace()
            {
                self.eat_horizontal_whitespace();
                self.push_range(SyntaxKind::Whitespace, start);
                self.frames.push(LexFrame::Markup(frame));
                return;
            }
        }

        if let Some(delimiter) = Self::inline_delimiter_kind(character) {
            self.push_character(delimiter, start, character);
            self.frames.push(LexFrame::Markup(frame));
            return;
        }

        if self.at_inline_escape() {
            self.push_character(SyntaxKind::Escape, start, '\\');
            let escaped_start = self.cursor;
            self.advance_character();
            self.push_range(SyntaxKind::ProseText, escaped_start);
            self.frames.push(LexFrame::Markup(frame));
            return;
        }

        if character == '$'
            && let Some(close_pos) = self.find_inline_math_close()
        {
            self.lex_inline_dollar_math(start, close_pos);
            self.frames.push(LexFrame::Markup(frame));
            return;
        }

        if self.at_directive_trigger(false) {
            self.frames.push(LexFrame::Markup(frame));
            self.lex_at_trigger(false);
            return;
        }

        // Scan ordinary inline prose text.
        while let Some(ch) = self.current_character() {
            if Self::is_newline(ch)
                || Self::inline_delimiter_kind(ch).is_some()
                || self.at_inline_escape()
                || self.at_directive_trigger(self.cursor > start)
                || (ch == '$' && self.find_inline_math_close().is_some())
            {
                break;
            }
            if frame.kind == MarkupKind::Block {
                if ch == '{' {
                    frame.nested_depth += 1;
                    self.advance_character();
                    continue;
                }
                if ch == '}' {
                    if frame.nested_depth == 0 {
                        break;
                    }
                    frame.nested_depth -= 1;
                    self.advance_character();
                    continue;
                }
                if frame.nested_depth == 0
                    && Self::is_horizontal_whitespace(ch)
                    && self.only_horizontal_ws_before_closing_brace()
                {
                    break;
                }
            }
            self.advance_character();
        }
        self.push_range(SyntaxKind::ProseText, start);
        self.frames.push(LexFrame::Markup(frame));
    }

    fn lex_bracket_inline(&mut self, mut frame: MarkupFrame, start: usize, character: char) {
        if character == ']' && frame.nested_depth == 0 {
            self.push_character(SyntaxKind::RightBracket, start, character);
            if frame.reset_parent_line_start {
                self.reset_enclosing_markup_line_start();
            }
            return;
        }
        if let Some(delimiter) = Self::inline_delimiter_kind(character) {
            self.push_character(delimiter, start, character);
            self.frames.push(LexFrame::Markup(frame));
            return;
        }
        if self.at_inline_escape() {
            self.push_character(SyntaxKind::Escape, start, '\\');
            let escaped_start = self.cursor;
            self.advance_character();
            self.push_range(SyntaxKind::Text, escaped_start);
            self.frames.push(LexFrame::Markup(frame));
            return;
        }
        if character == '$'
            && let Some(close_pos) = self.find_inline_math_close()
        {
            self.lex_inline_dollar_math(start, close_pos);
            self.frames.push(LexFrame::Markup(frame));
            return;
        }
        if self.at_directive_trigger(false) {
            self.frames.push(LexFrame::Markup(frame));
            self.lex_at_trigger(false);
            return;
        }

        while let Some(ch) = self.current_character() {
            if Self::inline_delimiter_kind(ch).is_some()
                || self.at_inline_escape()
                || self.at_directive_trigger(self.cursor > start)
                || (ch == '$' && self.find_inline_math_close().is_some())
            {
                break;
            }
            if ch == '[' {
                frame.nested_depth += 1;
                self.advance_character();
                continue;
            }
            if ch == ']' {
                if frame.nested_depth == 0 {
                    break;
                }
                frame.nested_depth -= 1;
                self.advance_character();
                continue;
            }
            self.advance_character();
        }
        self.push_range(SyntaxKind::Text, start);
        self.frames.push(LexFrame::Markup(frame));
    }

    fn lex_at_trigger(&mut self, started_at_line_start: bool) {
        let at_start = self.cursor;
        self.push_character(SyntaxKind::At, at_start, '@');

        if self.current_character() == Some('{') {
            let brace_start = self.cursor;
            self.push_character(SyntaxKind::LeftBrace, brace_start, '{');
            self.frames.push(LexFrame::Code(CodeFrame::interp_brace()));
            return;
        }

        let path_start = self.cursor;
        let first_start = self.cursor;
        if self
            .current_character()
            .is_some_and(Self::is_identifier_start)
        {
            self.advance_character();
            while self
                .current_character()
                .is_some_and(Self::is_identifier_continue)
            {
                self.advance_character();
            }
        }
        let first_text = &self.source[first_start..self.cursor];

        // Control-flow directives (`@if`, `@else`, `@for`, `@match`).
        match first_text {
            "if" => {
                self.push_range(SyntaxKind::IfKeyword, first_start);
                self.frames
                    .push(LexFrame::Code(CodeFrame::control_head(false)));
                return;
            }
            "for" => {
                self.push_range(SyntaxKind::ForKeyword, first_start);
                self.frames
                    .push(LexFrame::Code(CodeFrame::control_head(false)));
                return;
            }
            "match" => {
                self.push_range(SyntaxKind::MatchKeyword, first_start);
                self.frames
                    .push(LexFrame::Code(CodeFrame::control_head(true)));
                return;
            }
            "else" => {
                self.push_range(SyntaxKind::ElseKeyword, first_start);
                self.frames.push(LexFrame::DirectiveTail(DirectiveTail {
                    allow_bracket: false,
                    allow_brace: true,
                    exclusive_body: false,
                    allow_ws_before_bracket: false,
                    allow_ws_before_brace: true,
                    allow_newline: false,
                    reset_parent_line_start: true,
                    sdt_mode: false,
                    math_mode: false,
                    code_mode: false,
                }));
                return;
            }
            _ => {
                self.push_range(SyntaxKind::Identifier, first_start);
            }
        }

        // Consume any immediately attached `.ident` or `?.ident` path segments.
        loop {
            let rest = &self.source[self.cursor..];
            if let Some(after_dot) = rest.strip_prefix("?.")
                && after_dot
                    .chars()
                    .next()
                    .is_some_and(Self::is_identifier_start)
            {
                let op_start = self.cursor;
                self.cursor += 2;
                self.push_range(SyntaxKind::OptionalDot, op_start);
            } else if let Some(after_dot) = rest.strip_prefix('.')
                && after_dot
                    .chars()
                    .next()
                    .is_some_and(Self::is_identifier_start)
            {
                let op_start = self.cursor;
                self.cursor += 1;
                self.push_range(SyntaxKind::Dot, op_start);
            } else {
                break;
            }
            let seg_start = self.cursor;
            self.advance_character();
            while self
                .current_character()
                .is_some_and(Self::is_identifier_continue)
            {
                self.advance_character();
            }
            self.push_range(SyntaxKind::Identifier, seg_start);
        }

        let full_path = &self.source[path_start..self.cursor];
        let (
            allow_bracket,
            allow_brace,
            exclusive_body,
            reset_parent_line_start,
            sdt_mode,
            math_mode,
            code_mode,
        ) = DirectiveTail::spec(full_path);

        // Support `@include "path.wdsl"` shorthand in addition to `@include("path.wdsl")`.
        if full_path == "include"
            && self.peek_tail_opener('(', true, false).is_none()
            && let Some(quote_offset) = self.peek_tail_opener('"', true, false)
        {
            self.emit_tail_layout_until(quote_offset);
            self.lex_string_literal('"');
            self.reset_enclosing_markup_line_start();
            return;
        }

        let is_user_block_callable = started_at_line_start
            && !allow_bracket
            && !allow_brace
            && !reset_parent_line_start
            && !matches!(
                full_path,
                "image" | "symbol" | "br" | "tab" | "page_break" | "column_break" | "document"
            )
            && !full_path.starts_with("word.")
            && !full_path.starts_with("sdt.");
        let allow_ws_before_paren = allow_bracket
            || allow_brace
            || reset_parent_line_start
            || full_path == "image"
            || full_path == "symbol"
            || full_path.starts_with("word.");

        if let Some(paren_offset) = self.peek_tail_opener('(', allow_ws_before_paren, false) {
            self.emit_tail_layout_until(paren_offset);
            let paren_start = self.cursor;
            self.push_character(SyntaxKind::LeftParen, paren_start, '(');
            if allow_bracket || allow_brace || reset_parent_line_start || is_user_block_callable {
                self.frames.push(LexFrame::DirectiveTail(DirectiveTail {
                    allow_bracket,
                    allow_brace: allow_brace || is_user_block_callable,
                    exclusive_body,
                    allow_ws_before_bracket: true,
                    allow_ws_before_brace: true,
                    allow_newline: !is_user_block_callable,
                    reset_parent_line_start,
                    sdt_mode,
                    math_mode,
                    code_mode,
                }));
            }
            self.frames.push(LexFrame::Code(CodeFrame::paren()));
            return;
        }

        if allow_bracket
            || allow_brace
            || (is_user_block_callable && self.peek_tail_opener('{', true, false).is_some())
        {
            self.frames.push(LexFrame::DirectiveTail(DirectiveTail {
                allow_bracket,
                allow_brace: allow_brace || is_user_block_callable,
                exclusive_body,
                allow_ws_before_bracket: started_at_line_start,
                allow_ws_before_brace: true,
                allow_newline: false,
                reset_parent_line_start: reset_parent_line_start || is_user_block_callable,
                sdt_mode,
                math_mode,
                code_mode,
            }));
        } else if reset_parent_line_start {
            self.reset_enclosing_markup_line_start();
        }
    }

    pub(super) fn lex_directive_tail(&mut self) {
        let Some(LexFrame::DirectiveTail(mut tail)) = self.frames.pop() else {
            return;
        };

        if tail.allow_bracket
            && let Some(target_offset) =
                self.peek_tail_opener('[', tail.allow_ws_before_bracket, tail.allow_newline)
        {
            self.emit_tail_layout_until(target_offset);
            let bracket_start = self.cursor;
            self.push_character(SyntaxKind::LeftBracket, bracket_start, '[');
            if tail.math_mode {
                self.lex_balanced_math_body('[', ']', SyntaxKind::RightBracket);
                return;
            }
            let reset = if tail.sdt_mode {
                false
            } else {
                tail.reset_parent_line_start
            };
            if tail.allow_brace && !tail.exclusive_body {
                tail.allow_bracket = false;
                tail.allow_ws_before_brace = true;
                tail.allow_newline = false;
                self.frames.push(LexFrame::DirectiveTail(tail));
                self.frames
                    .push(LexFrame::Markup(MarkupFrame::bracket_inline(false)));
            } else {
                self.frames
                    .push(LexFrame::Markup(MarkupFrame::bracket_inline(reset)));
            }
            return;
        }

        if tail.allow_brace
            && let Some(target_offset) =
                self.peek_tail_opener('{', tail.allow_ws_before_brace, tail.allow_newline)
        {
            self.emit_tail_layout_until(target_offset);
            let brace_start = self.cursor;
            self.push_character(SyntaxKind::LeftBrace, brace_start, '{');
            if tail.math_mode {
                self.lex_balanced_math_body('{', '}', SyntaxKind::RightBrace);
                self.reset_enclosing_markup_line_start();
                return;
            }
            if tail.code_mode {
                self.lex_balanced_code_body();
                self.reset_enclosing_markup_line_start();
                return;
            }
            let reset = if tail.sdt_mode {
                true
            } else {
                tail.reset_parent_line_start
            };
            self.frames
                .push(LexFrame::Markup(MarkupFrame::block(reset)));
            return;
        }

        if tail.reset_parent_line_start {
            self.reset_enclosing_markup_line_start();
        }
    }

    fn peek_tail_opener(
        &self,
        expected: char,
        allow_ws: bool,
        allow_newline: bool,
    ) -> Option<usize> {
        let mut probe = self.cursor;
        if allow_ws {
            while let Some(ch) = self.source[probe..].chars().next() {
                if Self::is_horizontal_whitespace(ch) || (allow_newline && Self::is_newline(ch)) {
                    probe += ch.len_utf8();
                } else {
                    break;
                }
            }
        }
        self.source[probe..].starts_with(expected).then_some(probe)
    }

    fn emit_tail_layout_until(&mut self, target: usize) {
        while self.cursor < target {
            let start = self.cursor;
            let Some(ch) = self.current_character() else {
                break;
            };
            if Self::is_newline(ch) {
                self.lex_newline_token();
            } else {
                while self.cursor < target
                    && self
                        .current_character()
                        .is_some_and(Self::is_horizontal_whitespace)
                {
                    self.advance_character();
                }
                self.push_range(SyntaxKind::Whitespace, start);
            }
        }
    }

    fn at_directive_trigger(&self, scanning_prose: bool) -> bool {
        let rest = &self.source[self.cursor..];
        let Some(after_at) = rest.strip_prefix('@') else {
            return false;
        };
        if after_at.starts_with('{') {
            return true;
        }
        if !after_at
            .chars()
            .next()
            .is_some_and(Self::is_identifier_start)
        {
            return false;
        }
        let preceded_by_prose = scanning_prose
            || self.tokens.last().is_some_and(|token| {
                matches!(token.kind(), SyntaxKind::ProseText | SyntaxKind::Text)
            });
        let preceded_by_ascii_ident = preceded_by_prose
            && self.source[..self.cursor]
                .chars()
                .next_back()
                .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        !preceded_by_ascii_ident || Self::looks_like_attached_inline_directive(after_at)
    }

    fn looks_like_attached_inline_directive(after_at: &str) -> bool {
        let mut chars = after_at.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        if !Self::is_identifier_start(first) {
            return false;
        }
        let mut offset = first.len_utf8();
        while let Some(ch) = after_at[offset..].chars().next() {
            if Self::is_identifier_continue(ch) {
                offset += ch.len_utf8();
            } else {
                break;
            }
        }
        loop {
            let rest = &after_at[offset..];
            let sep_len = if let Some(after_dot) = rest.strip_prefix("?.")
                && after_dot
                    .chars()
                    .next()
                    .is_some_and(Self::is_identifier_start)
            {
                2
            } else if let Some(after_dot) = rest.strip_prefix('.')
                && after_dot
                    .chars()
                    .next()
                    .is_some_and(Self::is_identifier_start)
            {
                1
            } else {
                break;
            };
            offset += sep_len;
            while let Some(ch) = after_at[offset..].chars().next() {
                if Self::is_identifier_continue(ch) {
                    offset += ch.len_utf8();
                } else {
                    break;
                }
            }
        }
        let path = &after_at[..offset];
        let tail = &after_at[offset..];
        let (allow_bracket, allow_brace, _, reset_parent_line_start, _, _, _) =
            DirectiveTail::spec(path);
        if reset_parent_line_start {
            return false;
        }
        if tail.starts_with('(') {
            return true;
        }
        if allow_bracket && tail.starts_with('[') {
            return true;
        }
        allow_brace
            && tail
                .trim_start_matches(Self::is_horizontal_whitespace)
                .starts_with('{')
    }

    fn at_inline_escape(&self) -> bool {
        self.source[self.cursor..]
            .strip_prefix('\\')
            .and_then(|rest| rest.chars().next())
            .is_some_and(|ch| {
                matches!(
                    ch,
                    '*' | '_' | '^' | '~' | '@' | '$' | '[' | ']' | '{' | '}' | '\\'
                )
            })
    }

    fn find_inline_math_close(&self) -> Option<usize> {
        let rest = &self.source[self.cursor..];
        let after_open = rest.strip_prefix('$')?;
        let first = after_open.chars().next()?;
        if first == '$' || Self::is_horizontal_whitespace(first) || Self::is_newline(first) {
            return None;
        }
        let mut offset = 1_usize;
        let mut prev_char = first;
        while offset < rest.len() {
            let ch = rest[offset..].chars().next()?;
            if Self::is_newline(ch) {
                return None;
            }
            if ch == '\\' {
                offset += 1;
                if offset < rest.len() {
                    let escaped = rest[offset..].chars().next()?;
                    if Self::is_newline(escaped) {
                        return None;
                    }
                    prev_char = escaped;
                    offset += escaped.len_utf8();
                }
                continue;
            }
            if ch == '$' {
                if Self::is_horizontal_whitespace(prev_char) {
                    return None;
                }
                let after_close = &rest[offset + 1..];
                if after_close
                    .chars()
                    .next()
                    .is_some_and(|next| next.is_ascii_digit() || next == '$')
                {
                    return None;
                }
                return Some(self.cursor + offset);
            }
            prev_char = ch;
            offset += ch.len_utf8();
        }
        None
    }

    fn lex_inline_dollar_math(&mut self, start: usize, close_pos: usize) {
        self.push_character(SyntaxKind::Dollar, start, '$');
        let content_start = self.cursor;
        if close_pos > content_start {
            self.cursor = close_pos;
            self.push_range(SyntaxKind::MathContent, content_start);
        }
        let close_start = self.cursor;
        self.push_character(SyntaxKind::Dollar, close_start, '$');
    }

    fn lex_double_dollar_math_body(&mut self) {
        let content_start = self.cursor;
        let bytes = self.source.as_bytes();
        while self.cursor < bytes.len() {
            if bytes[self.cursor] == b'\\' && self.cursor + 1 < bytes.len() {
                self.advance_character();
                self.advance_character();
                continue;
            }
            if self.source[self.cursor..].starts_with("$$") {
                if self.cursor > content_start {
                    self.push_range(SyntaxKind::MathContent, content_start);
                }
                let close_start = self.cursor;
                self.cursor += 2;
                self.push_range(SyntaxKind::DoubleDollar, close_start);
                return;
            }
            self.advance_character();
        }
        if self.cursor > content_start {
            self.push_range(SyntaxKind::MathContent, content_start);
        }
    }

    fn lex_balanced_code_body(&mut self) {
        let content_start = self.cursor;
        let mut depth = 1_u32;
        while let Some(ch) = self.current_character() {
            // Skip single-line string literals `"..."` so braces inside strings don't unbalance `{ ... }`.
            if ch == '"' {
                self.advance_character();
                while let Some(inner) = self.current_character() {
                    if inner == '\\' {
                        self.advance_character();
                        if self
                            .current_character()
                            .is_some_and(|c| !Self::is_newline(c))
                        {
                            self.advance_character();
                        }
                        continue;
                    }
                    if Self::is_newline(inner) {
                        break;
                    }
                    self.advance_character();
                    if inner == '"' {
                        break;
                    }
                }
                continue;
            }
            // Skip exact char literals `'{'` / `'}'` without disturbing Rust lifetimes like `'a`.
            if ch == '\''
                && (self.source[self.cursor..].starts_with("'{'")
                    || self.source[self.cursor..].starts_with("'}'"))
            {
                self.cursor += 3;
                continue;
            }
            if ch == '{' {
                depth += 1;
                self.advance_character();
                continue;
            }
            if ch == '}' {
                depth -= 1;
                if depth == 0 {
                    if self.cursor > content_start {
                        self.push_range(SyntaxKind::CodeContent, content_start);
                    }
                    let close_start = self.cursor;
                    self.push_character(SyntaxKind::RightBrace, close_start, '}');
                    return;
                }
                self.advance_character();
                continue;
            }
            self.advance_character();
        }
        if self.cursor > content_start {
            self.push_range(SyntaxKind::CodeContent, content_start);
        }
    }

    fn lex_balanced_math_body(&mut self, open: char, close: char, close_kind: SyntaxKind) {
        let content_start = self.cursor;
        let mut depth = 1_u32;
        while let Some(ch) = self.current_character() {
            if ch == '\\' {
                self.advance_character();
                if self.current_character().is_some() {
                    self.advance_character();
                }
                continue;
            }
            if ch == open {
                depth += 1;
                self.advance_character();
                continue;
            }
            if ch == close {
                depth -= 1;
                if depth == 0 {
                    if self.cursor > content_start {
                        self.push_range(SyntaxKind::MathContent, content_start);
                    }
                    let close_start = self.cursor;
                    self.push_character(close_kind, close_start, close);
                    return;
                }
                self.advance_character();
                continue;
            }
            self.advance_character();
        }
        if self.cursor > content_start {
            self.push_range(SyntaxKind::MathContent, content_start);
        }
    }

    fn only_horizontal_ws_before_closing_brace(&self) -> bool {
        let rest = self.source[self.cursor..].trim_start_matches(Self::is_horizontal_whitespace);
        rest.starts_with('}')
    }

    const fn inline_delimiter_kind(character: char) -> Option<SyntaxKind> {
        match character {
            '*' => Some(SyntaxKind::Asterisk),
            '_' => Some(SyntaxKind::Underscore),
            '^' => Some(SyntaxKind::Caret),
            '~' => Some(SyntaxKind::Tilde),
            _ => None,
        }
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
}
