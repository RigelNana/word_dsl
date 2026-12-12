use super::*;

impl<'source, 'tokens> Parser<'source, 'tokens> {
    pub(super) fn parse_prose_paragraph(&mut self) {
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
        }
        self.parse_inline_sequence(SyntaxKind::Newline);
        if self.at(SyntaxKind::Newline) {
            self.bump();
        }
        self.finish();
    }

    pub(super) fn parse_inline_sequence(&mut self, terminator: SyntaxKind) {
        let start = self.position;
        let end = self.inline_end(terminator);
        let pairs = self.match_inline_delimiters(start, end);
        self.parse_inline_range(start, end, &pairs);
    }

    pub(super) fn parse_required_inline_sequence(&mut self, terminator: SyntaxKind) {
        if self.inline_end(terminator) == self.position {
            self.expected(SyntaxKind::InlineSequence);
        }
        self.parse_inline_sequence(terminator);
    }

    fn parse_inline_range(&mut self, base: usize, end: usize, pairs: &[Option<InlinePair>]) {
        self.start(SyntaxKind::InlineSequence);
        while self.position < end {
            let pair = pairs[self.position - base];
            if let Some(pair) = pair {
                self.start(pair.style.syntax_kind());
                for _ in 0..pair.width {
                    self.bump();
                }
                self.parse_inline_range(base, pair.close_start, pairs);
                for _ in 0..pair.width {
                    self.bump();
                }
                self.finish();
            } else if self.at(SyntaxKind::Dollar) {
                self.parse_inline_dollar_math();
            } else if self.at(SyntaxKind::At) {
                self.parse_inline_at();
            } else {
                self.start(SyntaxKind::InlineText);
                loop {
                    self.bump();
                    if self.position >= end
                        || pairs[self.position - base].is_some()
                        || self.at(SyntaxKind::At)
                        || self.at(SyntaxKind::Dollar)
                    {
                        break;
                    }
                }
                self.finish();
            }
        }
        self.finish();
    }

    fn parse_inline_at(&mut self) {
        let Some(next) = self.tokens.get(self.position + 1).copied() else {
            self.unexpected_current();
            self.bump();
            return;
        };
        if next.kind() == SyntaxKind::LeftBrace {
            self.parse_braced_value_interpolation();
            return;
        }
        if next.kind() != SyntaxKind::Identifier {
            self.unexpected_current();
            self.bump();
            return;
        }

        let name = next.text(self.source);
        if let Some(second) = self.dotted_second_identifier(self.position + 1) {
            match name {
                "word" => {
                    self.parse_field_interpolation();
                    return;
                }
                "sdt" => {
                    self.parse_inline_content_control();
                    return;
                }
                _ => {
                    let _ = second;
                    self.parse_at_value_interpolation();
                    return;
                }
            }
        }

        match name {
            "span" => self.parse_span(),
            "bookmark" => self.parse_bookmark(),
            "comment" => self.parse_comment(),
            "ins" | "del" => self.parse_revision(),
            "footnote" | "endnote" => self.parse_note(),
            "br" | "page_break" | "column_break" => self.parse_inline_break(),
            "tab" => self.parse_inline_tab(),
            "symbol" => self.parse_inline_symbol(),
            "link" => self.parse_link(),
            "image" => self.parse_inline_image(),
            "math" => self.parse_inline_math(),
            "cite" => self.parse_cite(),
            _ => self.parse_at_value_interpolation(),
        }
    }

    fn parse_braced_value_interpolation(&mut self) {
        self.start(SyntaxKind::ValueInterpolation);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::LeftBrace);
        self.eat_expression_layout();
        self.parse_expression();
        self.eat_expression_layout();
        self.expect(SyntaxKind::RightBrace);
        self.finish();
    }

    fn parse_at_value_interpolation(&mut self) {
        self.start(SyntaxKind::ValueInterpolation);
        self.expect(SyntaxKind::At);
        self.start(SyntaxKind::Expression);
        if self.is_call_expression_at(self.position) {
            self.parse_call_expression();
        } else if matches!(
            self.tokens.get(self.position + 1).map(|t| t.kind()),
            Some(SyntaxKind::Dot | SyntaxKind::OptionalDot)
        ) {
            self.parse_qualified_name_expression();
        } else {
            self.expect(SyntaxKind::Identifier);
        }
        self.finish();
        self.finish();
    }

    fn parse_field_interpolation(&mut self) {
        self.start(SyntaxKind::FieldInterpolation);
        self.expect(SyntaxKind::At);
        self.start(SyntaxKind::FieldCall);
        self.expect(SyntaxKind::Identifier);
        self.expect(SyntaxKind::Dot);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        self.finish();
        self.finish();
    }

    fn parse_cite(&mut self) {
        self.start(SyntaxKind::Cite);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        self.finish();
    }

    fn parse_note(&mut self) {
        self.start(SyntaxKind::Note);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
        }
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_document_body(true, false, false);
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    fn parse_bookmark(&mut self) {
        self.start(SyntaxKind::Bookmark);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        if self.expect(SyntaxKind::LeftBracket) {
            self.parse_inline_sequence(SyntaxKind::RightBracket);
            self.expect(SyntaxKind::RightBracket);
        }
        self.finish();
    }

    fn parse_inline_image(&mut self) {
        self.start(SyntaxKind::Image);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        self.finish();
    }

    fn parse_inline_break(&mut self) {
        self.start(SyntaxKind::InlineBreak);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        }
        self.finish();
    }

    fn parse_inline_tab(&mut self) {
        self.start(SyntaxKind::InlineTab);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        }
        self.finish();
    }

    fn parse_inline_symbol(&mut self) {
        self.start(SyntaxKind::InlineSymbol);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        self.finish();
    }

    fn parse_inline_dollar_math(&mut self) {
        self.start(SyntaxKind::InlineMath);
        self.expect(SyntaxKind::Dollar);
        if self.at(SyntaxKind::MathContent) {
            self.bump();
        }
        self.expect(SyntaxKind::Dollar);
        self.finish();
    }

    fn parse_inline_math(&mut self) {
        self.start(SyntaxKind::InlineMath);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        let has_args = if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
            true
        } else {
            false
        };
        if self.at(SyntaxKind::LeftBracket) {
            self.bump();
            if self.at(SyntaxKind::MathContent) {
                self.bump();
            }
            self.expect(SyntaxKind::RightBracket);
        } else if !has_args {
            self.expected(SyntaxKind::LeftBracket);
        }
        self.finish();
    }

    fn parse_link(&mut self) {
        self.start(SyntaxKind::Link);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        if self.expect(SyntaxKind::LeftBracket) {
            self.parse_inline_sequence(SyntaxKind::RightBracket);
            self.expect(SyntaxKind::RightBracket);
        }
        self.finish();
    }

    fn parse_comment(&mut self) {
        self.start(SyntaxKind::Comment);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        if self.expect(SyntaxKind::LeftBracket) {
            self.parse_inline_sequence(SyntaxKind::RightBracket);
            self.expect(SyntaxKind::RightBracket);
        }
        self.eat_horizontal_whitespace();
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_document_body(true, false, false);
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    fn parse_revision(&mut self) {
        self.start(SyntaxKind::Revision);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        if self.expect(SyntaxKind::LeftBracket) {
            self.parse_inline_sequence(SyntaxKind::RightBracket);
            self.expect(SyntaxKind::RightBracket);
        }
        self.finish();
    }

    fn parse_span(&mut self) {
        self.start(SyntaxKind::Span);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        if self.expect(SyntaxKind::LeftBracket) {
            self.parse_inline_sequence(SyntaxKind::RightBracket);
            self.expect(SyntaxKind::RightBracket);
        }
        self.finish();
    }

    fn parse_inline_content_control(&mut self) {
        self.start(SyntaxKind::ContentControl);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.expect(SyntaxKind::Dot);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
        }
        if self.expect(SyntaxKind::LeftBracket) {
            self.parse_inline_sequence(SyntaxKind::RightBracket);
            self.expect(SyntaxKind::RightBracket);
        }
        self.finish();
    }

    fn inline_end(&self, terminator: SyntaxKind) -> usize {
        let mut paren_depth = 0_u32;
        let mut block_depth = 0_u32;
        let mut inline_depth = 0_u32;
        for (offset, token) in self.tokens[self.position..].iter().enumerate() {
            let at_top = paren_depth == 0 && block_depth == 0 && inline_depth == 0;
            if at_top {
                if token.kind() == terminator {
                    return self.position + offset;
                }
                if terminator == SyntaxKind::Newline {
                    if token.kind() == SyntaxKind::RightBrace {
                        return self.position + offset;
                    }
                    if token.kind() == SyntaxKind::Whitespace
                        && self
                            .tokens
                            .get(self.position + offset + 1)
                            .map(|next| next.kind())
                            == Some(SyntaxKind::RightBrace)
                    {
                        return self.position + offset;
                    }
                }
            }
            match token.kind() {
                SyntaxKind::LeftParen => paren_depth += 1,
                SyntaxKind::RightParen => paren_depth = paren_depth.saturating_sub(1),
                SyntaxKind::LeftBrace => block_depth += 1,
                SyntaxKind::RightBrace => block_depth = block_depth.saturating_sub(1),
                SyntaxKind::LeftBracket => inline_depth += 1,
                SyntaxKind::RightBracket => inline_depth = inline_depth.saturating_sub(1),
                _ => {}
            }
        }
        self.tokens.len()
    }

    fn match_inline_delimiters(&self, start: usize, end: usize) -> Vec<Option<InlinePair>> {
        let mut pairs = vec![None; end - start];
        let mut stack = Vec::new();
        let mut position = start;
        let mut paren_depth = 0_u32;
        let mut block_depth = 0_u32;
        let mut inline_depth = 0_u32;

        while position < end {
            let delimiter_kind = self.tokens[position].kind();
            match delimiter_kind {
                SyntaxKind::LeftParen => paren_depth += 1,
                SyntaxKind::RightParen => paren_depth = paren_depth.saturating_sub(1),
                SyntaxKind::LeftBrace => block_depth += 1,
                SyntaxKind::RightBrace => block_depth = block_depth.saturating_sub(1),
                SyntaxKind::LeftBracket => inline_depth += 1,
                SyntaxKind::RightBracket => inline_depth = inline_depth.saturating_sub(1),
                _ => {}
            }
            if paren_depth > 0
                || block_depth > 0
                || inline_depth > 0
                || matches!(
                    delimiter_kind,
                    SyntaxKind::RightParen | SyntaxKind::RightBrace | SyntaxKind::RightBracket
                )
            {
                position += 1;
                continue;
            }
            if !Self::is_inline_delimiter(delimiter_kind) {
                position += 1;
                continue;
            }

            let run_start = position;
            while position < end && self.tokens[position].kind() == delimiter_kind {
                position += 1;
            }
            let width = position - run_start;
            let Some((segments, segment_count)) =
                Self::inline_delimiter_segments(delimiter_kind, width)
            else {
                continue;
            };
            let segments = &segments[..segment_count];

            let previous = self.character_before(run_start);
            let next = self.character_after(position - 1);
            let relaxed_flanking = delimiter_kind != SyntaxKind::Asterisk || width >= 2;
            let can_open = next.is_some_and(|character| !character.is_whitespace())
                && (relaxed_flanking || previous.is_none_or(Self::is_inline_boundary));
            let can_close = previous.is_some_and(|character| !character.is_whitespace())
                && (relaxed_flanking || next.is_none_or(Self::is_inline_boundary));

            let closed = can_close
                && Self::close_delimiters(&mut stack, &mut pairs, start, run_start, segments);
            if can_open && !closed {
                Self::open_delimiters(&mut stack, run_start, segments);
            }
        }

        pairs
    }

    fn is_inline_delimiter(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            SyntaxKind::Asterisk | SyntaxKind::Underscore | SyntaxKind::Caret | SyntaxKind::Tilde
        )
    }

    fn inline_delimiter_segments(
        kind: SyntaxKind,
        width: usize,
    ) -> Option<([(InlineStyle, usize); 2], usize)> {
        let empty = (InlineStyle::Emphasis, 0);
        match (kind, width) {
            (SyntaxKind::Asterisk, 1) => Some(([(InlineStyle::Emphasis, 1), empty], 1)),
            (SyntaxKind::Asterisk, 2) => Some(([(InlineStyle::Strong, 2), empty], 1)),
            (SyntaxKind::Asterisk, 3) => {
                Some(([(InlineStyle::Strong, 2), (InlineStyle::Emphasis, 1)], 2))
            }
            (SyntaxKind::Underscore, 2) => Some(([(InlineStyle::Underline, 2), empty], 1)),
            (SyntaxKind::Caret, 1) => Some(([(InlineStyle::Superscript, 1), empty], 1)),
            (SyntaxKind::Tilde, 1) => Some(([(InlineStyle::Subscript, 1), empty], 1)),
            (SyntaxKind::Tilde, 2) => Some(([(InlineStyle::Strikethrough, 2), empty], 1)),
            _ => None,
        }
    }

    fn open_delimiters(
        stack: &mut Vec<OpenDelimiter>,
        run_start: usize,
        segments: &[(InlineStyle, usize)],
    ) {
        let mut start = run_start;
        for &(style, width) in segments {
            stack.push(OpenDelimiter {
                start,
                width,
                style,
            });
            start += width;
        }
    }

    fn close_delimiters(
        stack: &mut Vec<OpenDelimiter>,
        pairs: &mut [Option<InlinePair>],
        base: usize,
        run_start: usize,
        segments: &[(InlineStyle, usize)],
    ) -> bool {
        if stack.len() < segments.len() {
            return false;
        }

        let mut matched = [None; 2];
        let mut close_start = run_start;
        for (index, &(style, width)) in segments.iter().rev().enumerate() {
            let opener = stack[stack.len() - 1 - index];
            if opener.style != style || opener.width != width {
                return false;
            }
            matched[index] = Some((opener, close_start));
            close_start += width;
        }

        for (opener, close_start) in matched.into_iter().take(segments.len()).flatten() {
            pairs[opener.start - base] = Some(InlinePair {
                close_start,
                width: opener.width,
                style: opener.style,
            });
        }
        stack.truncate(stack.len() - segments.len());
        true
    }

    fn character_before(&self, token_position: usize) -> Option<char> {
        let byte_offset = u32::from(self.tokens[token_position].range().start()) as usize;
        self.source[..byte_offset].chars().next_back()
    }

    fn character_after(&self, token_position: usize) -> Option<char> {
        let byte_offset = u32::from(self.tokens[token_position].range().end()) as usize;
        self.source[byte_offset..].chars().next()
    }

    fn is_inline_boundary(character: char) -> bool {
        character.is_whitespace()
            || Self::is_cjk_word_boundary(character)
            || (character != '_' && !unicode_ident::is_xid_continue(character))
    }

    const fn is_cjk_word_boundary(character: char) -> bool {
        matches!(
            character as u32,
            0x3040..=0x30FF
                | 0x3400..=0x4DBF
                | 0x4E00..=0x9FFF
                | 0xAC00..=0xD7AF
                | 0xF900..=0xFAFF
                | 0x20000..=0x2CEAF
        )
    }
}
