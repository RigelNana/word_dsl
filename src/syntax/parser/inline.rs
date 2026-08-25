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
            } else if self.at(SyntaxKind::InterpolationStart) {
                self.parse_field_interpolation();
            } else {
                self.start(SyntaxKind::InlineText);
                loop {
                    self.bump();
                    if self.position >= end
                        || pairs[self.position - base].is_some()
                        || self.at(SyntaxKind::InterpolationStart)
                    {
                        break;
                    }
                }
                self.finish();
            }
        }
        self.finish();
    }
    fn parse_field_interpolation(&mut self) {
        self.start(SyntaxKind::FieldInterpolation);
        self.expect(SyntaxKind::InterpolationStart);
        self.eat_expression_layout();
        self.start(SyntaxKind::FieldCall);
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        self.expect(SyntaxKind::Dot);
        self.eat_expression_layout();
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        self.finish();
        self.eat_expression_layout();
        self.expect(SyntaxKind::InterpolationEnd);
        self.finish();
    }

    fn inline_end(&self, terminator: SyntaxKind) -> usize {
        self.tokens[self.position..]
            .iter()
            .position(|token| token.kind() == terminator)
            .map_or(self.tokens.len(), |offset| self.position + offset)
    }

    fn match_inline_delimiters(&self, start: usize, end: usize) -> Vec<Option<InlinePair>> {
        let mut pairs = vec![None; end - start];
        let mut stack = Vec::new();
        let mut position = start;

        while position < end {
            let delimiter_kind = self.tokens[position].kind();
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
            let relaxed_flanking = delimiter_kind != SyntaxKind::Asterisk;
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
            || (character != '_' && !unicode_ident::is_xid_continue(character))
    }
}
