use super::*;

impl<'source, 'tokens> Parser<'source, 'tokens> {
    pub(super) fn parse_explicit_document(&mut self) {
        self.start(SyntaxKind::Document);
        self.bump();
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::LeftBrace);
        self.parse_document_body(true, true);
        self.expect(SyntaxKind::RightBrace);
        self.finish();
    }

    pub(super) fn parse_implicit_document(&mut self) {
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
}
