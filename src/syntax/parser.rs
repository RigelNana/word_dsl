use rowan::GreenNodeBuilder;

use super::lexer::Token;
use super::{SyntaxKind, WordLanguage};
use crate::diagnostic::Diagnostic;
use crate::source::SourceSpan;

pub(super) struct Parsed {
    pub(super) green: rowan::GreenNode,
    pub(super) diagnostics: Vec<Diagnostic>,
}

enum Event {
    Start(SyntaxKind),
    Token(usize),
    Finish,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MarkupLine {
    Prose,
    EscapedProse,
    Comment,
    Blank,
    Paragraph,
    Section,
    Heading,
    UnorderedListItem,
    OrderedListItem,
    List,
    Table,
    Image,
    Toc,
    Item,
    CloseDocument,
    Other,
    End,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum InlineStyle {
    Strong,
    Emphasis,
    Underline,
    Superscript,
    Subscript,
    Strikethrough,
}

impl InlineStyle {
    const fn syntax_kind(self) -> SyntaxKind {
        match self {
            Self::Strong => SyntaxKind::Strong,
            Self::Emphasis => SyntaxKind::Emphasis,
            Self::Underline => SyntaxKind::Underline,
            Self::Superscript => SyntaxKind::Superscript,
            Self::Subscript => SyntaxKind::Subscript,
            Self::Strikethrough => SyntaxKind::Strikethrough,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct OpenDelimiter {
    start: usize,
    width: usize,
    style: InlineStyle,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct InlinePair {
    close_start: usize,
    width: usize,
    style: InlineStyle,
}

pub(super) struct Parser<'source, 'tokens> {
    source: &'source str,
    tokens: &'tokens [Token],
    position: usize,
    events: Vec<Event>,
    diagnostics: Vec<Diagnostic>,
}

impl<'source, 'tokens> Parser<'source, 'tokens> {
    pub(super) fn new(source: &'source str, tokens: &'tokens [Token]) -> Self {
        Self {
            source,
            tokens,
            position: 0,
            events: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    pub(super) fn parse(mut self) -> Parsed {
        self.start(SyntaxKind::Root);
        self.eat_root_layout();
        while matches!(
            self.current_kind(),
            Some(SyntaxKind::MetadataKeyword | SyntaxKind::ThemeKeyword | SyntaxKind::StyleKeyword)
        ) {
            match self.current_kind() {
                Some(SyntaxKind::MetadataKeyword) => self.parse_metadata(),
                Some(SyntaxKind::ThemeKeyword) => self.parse_theme(),
                Some(SyntaxKind::StyleKeyword) => self.parse_style(),
                _ => unreachable!("declaration loop only accepts declaration keywords"),
            }
            self.eat_root_layout();
        }
        if self.at(SyntaxKind::DocumentKeyword) {
            self.parse_explicit_document();
            self.eat_root_layout();
            while !self.at_end() {
                self.unexpected_current();
                self.bump();
            }
        } else {
            self.parse_implicit_document();
        }
        self.finish();

        let mut builder = GreenNodeBuilder::new();
        for event in self.events {
            match event {
                Event::Start(kind) => {
                    builder.start_node(<WordLanguage as rowan::Language>::kind_to_raw(kind));
                }
                Event::Token(index) => {
                    let token = self.tokens[index];
                    builder.token(
                        <WordLanguage as rowan::Language>::kind_to_raw(token.kind()),
                        token.text(self.source),
                    );
                }
                Event::Finish => builder.finish_node(),
            }
        }

        Parsed {
            green: builder.finish(),
            diagnostics: self.diagnostics,
        }
    }

    fn parse_metadata(&mut self) {
        self.start(SyntaxKind::Metadata);
        self.expect(SyntaxKind::MetadataKeyword);
        self.eat_horizontal_whitespace();
        if !self.expect(SyntaxKind::LeftBrace) {
            self.finish();
            return;
        }
        self.eat_expression_layout();
        while !self.at_end() && !self.at(SyntaxKind::RightBrace) {
            if self.at(SyntaxKind::Identifier) {
                self.start(SyntaxKind::MetadataProperty);
                self.bump();
                self.eat_expression_layout();
                self.expect(SyntaxKind::Colon);
                self.eat_expression_layout();
                self.parse_expression();
                self.finish();
            } else {
                self.unexpected_current();
                self.bump();
            }
            self.eat_expression_layout();
            if self.at(SyntaxKind::Comma) {
                self.bump();
                self.eat_expression_layout();
            }
        }
        self.expect(SyntaxKind::RightBrace);
        self.finish();
    }
    fn parse_theme(&mut self) {
        self.start(SyntaxKind::Theme);
        self.expect(SyntaxKind::ThemeKeyword);
        self.eat_horizontal_whitespace();
        self.parse_property_block(SyntaxKind::ThemeProperty);
        self.finish();
    }

    fn parse_style(&mut self) {
        self.start(SyntaxKind::Style);
        self.expect(SyntaxKind::StyleKeyword);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::Colon);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        self.parse_property_block(SyntaxKind::StyleProperty);
        self.finish();
    }

    fn parse_property_block(&mut self, property_kind: SyntaxKind) {
        if !self.expect(SyntaxKind::LeftBrace) {
            return;
        }
        self.eat_expression_layout();
        while !self.at_end() && !self.at(SyntaxKind::RightBrace) {
            if self.at(SyntaxKind::Identifier) {
                self.start(property_kind);
                self.bump();
                self.eat_expression_layout();
                self.expect(SyntaxKind::Colon);
                self.eat_expression_layout();
                self.parse_expression();
                self.finish();
            } else {
                self.unexpected_current();
                self.bump();
            }
            self.eat_expression_layout();
            if self.at(SyntaxKind::Comma) {
                self.bump();
                self.eat_expression_layout();
            }
        }
        self.expect(SyntaxKind::RightBrace);
    }

    fn parse_explicit_document(&mut self) {
        self.start(SyntaxKind::Document);
        self.bump();
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::LeftBrace);
        self.parse_document_body(true, true);
        self.expect(SyntaxKind::RightBrace);
        self.finish();
    }

    fn parse_implicit_document(&mut self) {
        self.start(SyntaxKind::Document);
        self.parse_document_body(false, true);
        self.finish();
    }

    fn parse_document_body(&mut self, explicit: bool, allow_sections: bool) {
        loop {
            match self.markup_line() {
                MarkupLine::Section if allow_sections => self.parse_section(),
                MarkupLine::Section => {
                    self.eat_horizontal_whitespace();
                    self.unexpected_current();
                    self.parse_section();
                }
                MarkupLine::Prose | MarkupLine::EscapedProse => self.parse_prose_paragraph(),
                MarkupLine::Paragraph => self.parse_paragraph(),
                MarkupLine::Heading => self.parse_heading(),
                MarkupLine::UnorderedListItem | MarkupLine::OrderedListItem => {
                    self.parse_markdown_list()
                }
                MarkupLine::Toc => self.parse_toc(),
                MarkupLine::List => self.parse_explicit_list(),
                MarkupLine::Table => self.parse_table(),
                MarkupLine::Image => self.parse_image(),
                MarkupLine::Comment | MarkupLine::Blank => self.consume_layout_line(),
                MarkupLine::CloseDocument if explicit => {
                    self.eat_horizontal_whitespace();
                    break;
                }
                MarkupLine::End => break,
                MarkupLine::CloseDocument | MarkupLine::Item | MarkupLine::Other => {
                    self.eat_horizontal_whitespace();
                    self.unexpected_current();
                    self.bump();
                }
            }
        }
    }

    fn parse_section(&mut self) {
        self.start(SyntaxKind::Section);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::SectionKeyword);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_horizontal_whitespace();
        }
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_document_body(true, false);
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    fn parse_paragraph(&mut self) {
        self.start(SyntaxKind::Paragraph);
        self.eat_horizontal_whitespace();
        self.bump();
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_horizontal_whitespace();
        }
        if !self.expect(SyntaxKind::LeftBracket) {
            self.finish();
            return;
        }
        self.parse_inline_sequence(SyntaxKind::RightBracket);
        self.expect(SyntaxKind::RightBracket);
        self.finish();
    }

    fn parse_heading(&mut self) {
        self.start(SyntaxKind::Heading);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::HeadingMarker) {
            self.bump();
            self.expect(SyntaxKind::Whitespace);
            self.parse_required_inline_sequence(SyntaxKind::Newline);
            if self.at(SyntaxKind::Newline) {
                self.bump();
            }
        } else {
            self.expect(SyntaxKind::HeadingKeyword);
            self.eat_horizontal_whitespace();
            self.parse_argument_list();
            self.eat_horizontal_whitespace();
            if self.expect(SyntaxKind::LeftBracket) {
                self.parse_required_inline_sequence(SyntaxKind::RightBracket);
                self.expect(SyntaxKind::RightBracket);
            }
        }
        self.finish();
    }

    fn parse_table(&mut self) {
        self.start(SyntaxKind::Table);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::TableKeyword);
        self.eat_horizontal_whitespace();
        self.parse_argument_list();
        self.finish();
    }

    fn parse_image(&mut self) {
        self.start(SyntaxKind::Image);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::ImageKeyword);
        self.eat_horizontal_whitespace();
        self.parse_argument_list();
        self.finish();
    }

    fn parse_markdown_list(&mut self) {
        let ordered = self.markup_line() == MarkupLine::OrderedListItem;
        self.start(SyntaxKind::List);
        while self.markup_line()
            == if ordered {
                MarkupLine::OrderedListItem
            } else {
                MarkupLine::UnorderedListItem
            }
        {
            self.parse_markdown_list_item(ordered);
        }
        self.finish();
    }

    fn parse_markdown_list_item(&mut self, ordered: bool) {
        self.start(SyntaxKind::ListItem);
        self.eat_horizontal_whitespace();
        if ordered {
            self.start(SyntaxKind::OrderedListMarker);
            self.expect(SyntaxKind::IntegerLiteral);
            self.expect(SyntaxKind::Dot);
            self.finish();
        } else {
            self.expect(SyntaxKind::UnorderedListMarker);
        }
        self.expect(SyntaxKind::Whitespace);
        self.parse_required_inline_sequence(SyntaxKind::Newline);
        if self.at(SyntaxKind::Newline) {
            self.bump();
        }
        self.finish();
    }

    fn parse_explicit_list(&mut self) {
        self.start(SyntaxKind::List);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::ListKeyword);
        self.eat_horizontal_whitespace();
        self.parse_argument_list();
        self.eat_horizontal_whitespace();
        if !self.expect(SyntaxKind::LeftBrace) {
            self.finish();
            return;
        }

        let mut item_count = 0;
        loop {
            match self.markup_line() {
                MarkupLine::Item => {
                    self.parse_explicit_list_item();
                    item_count += 1;
                }
                MarkupLine::Comment | MarkupLine::Blank => self.consume_layout_line(),
                MarkupLine::CloseDocument => {
                    self.eat_horizontal_whitespace();
                    if item_count == 0 {
                        self.expected_description("list item");
                    }
                    self.bump();
                    break;
                }
                MarkupLine::End => {
                    self.expected(SyntaxKind::RightBrace);
                    break;
                }
                _ => {
                    self.eat_horizontal_whitespace();
                    self.unexpected_current();
                    self.bump();
                }
            }
        }
        self.finish();
    }

    fn parse_explicit_list_item(&mut self) {
        self.start(SyntaxKind::ListItem);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::ItemKeyword);
        self.eat_horizontal_whitespace();
        if self.expect(SyntaxKind::LeftBracket) {
            self.parse_required_inline_sequence(SyntaxKind::RightBracket);
            self.expect(SyntaxKind::RightBracket);
        }
        self.finish();
    }
    fn parse_toc(&mut self) {
        self.start(SyntaxKind::Toc);
        self.eat_horizontal_whitespace();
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
        self.consume_layout_line();
    }

    fn parse_argument_list(&mut self) {
        self.start(SyntaxKind::ArgumentList);
        if !self.expect(SyntaxKind::LeftParen) {
            self.finish();
            return;
        }
        self.eat_expression_layout();
        while !self.at_end() && !self.at(SyntaxKind::RightParen) {
            self.parse_named_argument();
            self.eat_expression_layout();
            if self.at(SyntaxKind::Comma) {
                self.bump();
                self.eat_expression_layout();
            } else if !self.at_end() && !self.at(SyntaxKind::RightParen) {
                self.unexpected_current();
                self.bump();
                self.eat_expression_layout();
            }
        }
        self.expect(SyntaxKind::RightParen);
        self.finish();
    }

    fn parse_named_argument(&mut self) {
        self.start(SyntaxKind::NamedArgument);
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        self.expect(SyntaxKind::Colon);
        self.eat_expression_layout();
        self.parse_expression();
        self.finish();
    }

    fn parse_expression(&mut self) {
        self.start(SyntaxKind::Expression);
        if self.at(SyntaxKind::Minus) {
            self.bump();
            self.eat_expression_layout();
        }
        match self.current_kind() {
            Some(SyntaxKind::LeftBracket) => self.parse_list_expression(),
            Some(SyntaxKind::LeftParen) => self.parse_record_expression(),
            Some(SyntaxKind::IntegerLiteral)
                if self.kind_after_expression_layout(self.position + 1)
                    == Some(SyntaxKind::RangeInclusive) =>
            {
                self.parse_integer_range_expression();
            }
            Some(SyntaxKind::Identifier)
                if self.kind_after_expression_layout(self.position + 1)
                    == Some(SyntaxKind::Dot) =>
            {
                self.parse_qualified_name_expression();
            }
            Some(
                SyntaxKind::StringLiteral
                | SyntaxKind::ColorLiteral
                | SyntaxKind::LengthLiteral
                | SyntaxKind::IntegerLiteral
                | SyntaxKind::DecimalLiteral
                | SyntaxKind::Identifier,
            ) => self.bump(),
            _ => {
                self.expected(SyntaxKind::Expression);
                if !self.at_end()
                    && !matches!(
                        self.current_kind(),
                        Some(SyntaxKind::Comma | SyntaxKind::RightBracket | SyntaxKind::RightParen)
                    )
                {
                    self.bump();
                }
            }
        }
        self.finish();
    }
    fn parse_qualified_name_expression(&mut self) {
        self.start(SyntaxKind::QualifiedNameExpression);
        self.expect(SyntaxKind::Identifier);
        while self.kind_after_expression_layout(self.position) == Some(SyntaxKind::Dot) {
            self.eat_expression_layout();
            self.bump();
            self.eat_expression_layout();
            self.expect(SyntaxKind::Identifier);
        }
        self.finish();
    }

    fn parse_integer_range_expression(&mut self) {
        self.start(SyntaxKind::IntegerRangeExpression);
        self.expect(SyntaxKind::IntegerLiteral);
        self.eat_expression_layout();
        self.expect(SyntaxKind::RangeInclusive);
        self.eat_expression_layout();
        self.expect(SyntaxKind::IntegerLiteral);
        self.finish();
    }

    fn parse_list_expression(&mut self) {
        self.start(SyntaxKind::ListExpression);
        self.expect(SyntaxKind::LeftBracket);
        self.eat_expression_layout();
        while !self.at_end() && !self.at(SyntaxKind::RightBracket) {
            self.parse_expression();
            self.eat_expression_layout();
            if self.at(SyntaxKind::Comma) {
                self.bump();
                self.eat_expression_layout();
            } else if !self.at_end() && !self.at(SyntaxKind::RightBracket) {
                self.unexpected_current();
                self.bump();
                self.eat_expression_layout();
            }
        }
        self.expect(SyntaxKind::RightBracket);
        self.finish();
    }

    fn parse_record_expression(&mut self) {
        self.start(SyntaxKind::RecordExpression);
        self.expect(SyntaxKind::LeftParen);
        self.eat_expression_layout();
        while !self.at_end() && !self.at(SyntaxKind::RightParen) {
            self.parse_named_argument();
            self.eat_expression_layout();
            if self.at(SyntaxKind::Comma) {
                self.bump();
                self.eat_expression_layout();
            } else if !self.at_end() && !self.at(SyntaxKind::RightParen) {
                self.unexpected_current();
                self.bump();
                self.eat_expression_layout();
            }
        }
        self.expect(SyntaxKind::RightParen);
        self.finish();
    }

    fn parse_prose_paragraph(&mut self) {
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
    fn parse_inline_sequence(&mut self, terminator: SyntaxKind) {
        let start = self.position;
        let end = self.inline_end(terminator);
        let pairs = self.match_inline_delimiters(start, end);
        self.parse_inline_range(start, end, &pairs);
    }

    fn parse_required_inline_sequence(&mut self, terminator: SyntaxKind) {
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

    fn markup_line(&self) -> MarkupLine {
        let position = self.position_after_horizontal_whitespace();
        match self.tokens.get(position).copied().map(Token::kind) {
            Some(SyntaxKind::ProseText | SyntaxKind::Asterisk | SyntaxKind::InterpolationStart) => {
                MarkupLine::Prose
            }
            Some(SyntaxKind::Escape) => MarkupLine::EscapedProse,
            Some(SyntaxKind::LineComment) => MarkupLine::Comment,
            Some(SyntaxKind::Newline) | None if position > self.position => MarkupLine::Blank,
            Some(SyntaxKind::Newline) => MarkupLine::Blank,
            Some(SyntaxKind::ParagraphKeyword) => MarkupLine::Paragraph,
            Some(SyntaxKind::SectionKeyword) => MarkupLine::Section,
            Some(SyntaxKind::HeadingMarker | SyntaxKind::HeadingKeyword) => MarkupLine::Heading,
            Some(SyntaxKind::UnorderedListMarker) => MarkupLine::UnorderedListItem,
            Some(SyntaxKind::IntegerLiteral) => MarkupLine::OrderedListItem,
            Some(SyntaxKind::ListKeyword) => MarkupLine::List,
            Some(SyntaxKind::ItemKeyword) => MarkupLine::Item,
            Some(SyntaxKind::TableKeyword) => MarkupLine::Table,
            Some(SyntaxKind::ImageKeyword) => MarkupLine::Image,
            Some(SyntaxKind::Identifier) if self.is_word_toc_line(position) => MarkupLine::Toc,
            Some(SyntaxKind::RightBrace) => MarkupLine::CloseDocument,
            None => MarkupLine::End,
            Some(_) => MarkupLine::Other,
        }
    }

    fn consume_layout_line(&mut self) {
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LineComment) {
            self.bump();
        }
        if self.at(SyntaxKind::Newline) {
            self.bump();
        }
    }

    fn eat_root_layout(&mut self) {
        while self.current_kind().is_some_and(Self::is_root_layout) {
            self.bump();
        }
    }

    fn eat_horizontal_whitespace(&mut self) {
        while self.at(SyntaxKind::Whitespace) {
            self.bump();
        }
    }

    fn eat_expression_layout(&mut self) {
        while self.current_kind().is_some_and(Self::is_root_layout) {
            self.bump();
        }
    }
    fn kind_after_expression_layout(&self, mut position: usize) -> Option<SyntaxKind> {
        while self
            .tokens
            .get(position)
            .copied()
            .map(Token::kind)
            .is_some_and(Self::is_root_layout)
        {
            position += 1;
        }
        self.tokens.get(position).copied().map(Token::kind)
    }

    fn is_word_toc_line(&self, position: usize) -> bool {
        let tokens = &self.tokens[position..];
        matches!(
            tokens,
            [namespace, dot, method, ..]
                if namespace.kind() == SyntaxKind::Identifier
                    && namespace.text(self.source) == "word"
                    && dot.kind() == SyntaxKind::Dot
                    && method.kind() == SyntaxKind::Identifier
                    && method.text(self.source) == "toc"
        )
    }

    fn position_after_horizontal_whitespace(&self) -> usize {
        let mut position = self.position;
        while self.tokens.get(position).copied().map(Token::kind) == Some(SyntaxKind::Whitespace) {
            position += 1;
        }
        position
    }

    const fn is_root_layout(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            SyntaxKind::Whitespace | SyntaxKind::Newline | SyntaxKind::LineComment
        )
    }

    fn expect(&mut self, kind: SyntaxKind) -> bool {
        if self.at(kind) {
            self.bump();
            true
        } else {
            self.expected(kind);
            false
        }
    }

    fn expected_description(&mut self, expected: &str) {
        self.diagnostics
            .push(Diagnostic::expected(expected, self.current_span()));
    }

    fn expected(&mut self, kind: SyntaxKind) {
        self.diagnostics.push(Diagnostic::expected(
            kind.description(),
            self.current_span(),
        ));
    }

    fn unexpected_current(&mut self) {
        let description = self
            .current_kind()
            .map_or("end of source", SyntaxKind::description);
        self.diagnostics
            .push(Diagnostic::unexpected(description, self.current_span()));
    }

    fn at(&self, kind: SyntaxKind) -> bool {
        self.current_kind() == Some(kind)
    }

    fn at_end(&self) -> bool {
        self.position >= self.tokens.len()
    }

    fn current_kind(&self) -> Option<SyntaxKind> {
        self.tokens.get(self.position).copied().map(Token::kind)
    }

    fn current_span(&self) -> SourceSpan {
        self.tokens.get(self.position).copied().map_or_else(
            || SourceSpan::empty(self.source.len() as u32),
            |token| SourceSpan::from_range(token.range()),
        )
    }

    fn start(&mut self, kind: SyntaxKind) {
        self.events.push(Event::Start(kind));
    }

    fn bump(&mut self) {
        self.events.push(Event::Token(self.position));
        self.position += 1;
    }

    fn finish(&mut self) {
        self.events.push(Event::Finish);
    }
}
