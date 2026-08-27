use super::*;

impl<'source, 'tokens> Parser<'source, 'tokens> {
    pub(super) fn parse_explicit_document(&mut self) {
        self.start(SyntaxKind::Document);
        self.bump();
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::LeftBrace);
        self.parse_document_body(true, true, false);
        self.expect(SyntaxKind::RightBrace);
        self.finish();
    }

    pub(super) fn parse_implicit_document(&mut self) {
        self.start(SyntaxKind::Document);
        self.parse_document_body(false, true, false);
        self.finish();
    }

    pub(super) fn parse_document_body(
        &mut self,
        explicit: bool,
        allow_sections: bool,
        allow_regions: bool,
    ) {
        loop {
            match self.markup_line() {
                MarkupLine::Section if allow_sections => self.parse_section(),
                MarkupLine::Section => {
                    self.eat_horizontal_whitespace();
                    self.unexpected_current();
                    self.parse_section();
                }
                MarkupLine::Header if allow_regions => self.parse_header_footer(true),
                MarkupLine::Footer if allow_regions => self.parse_header_footer(false),
                MarkupLine::Header => {
                    self.eat_horizontal_whitespace();
                    self.unexpected_current();
                    self.parse_header_footer(true);
                }
                MarkupLine::Footer => {
                    self.eat_horizontal_whitespace();
                    self.unexpected_current();
                    self.parse_header_footer(false);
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
                MarkupLine::Textbox => self.parse_textbox(),
                MarkupLine::ContentControl => self.parse_content_control_block(),
                MarkupLine::If => self.parse_if_block(BodyContext::Document),
                MarkupLine::For => self.parse_for_block(BodyContext::Document),
                MarkupLine::Match => self.parse_match_block(BodyContext::Document),
                MarkupLine::Call => self.parse_block_call(),
                MarkupLine::Comment | MarkupLine::Blank => self.consume_layout_line(),
                MarkupLine::CloseDocument if explicit => {
                    self.eat_horizontal_whitespace();
                    break;
                }
                MarkupLine::End => break,
                MarkupLine::CloseDocument
                | MarkupLine::Item
                | MarkupLine::Row
                | MarkupLine::Cell
                | MarkupLine::Other => {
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
            self.parse_document_body(true, false, true);
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    fn parse_header_footer(&mut self, header: bool) {
        self.start(if header {
            SyntaxKind::Header
        } else {
            SyntaxKind::Footer
        });
        self.eat_horizontal_whitespace();
        self.expect(if header {
            SyntaxKind::HeaderKeyword
        } else {
            SyntaxKind::FooterKeyword
        });
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        }
        self.eat_horizontal_whitespace();
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_document_body(true, false, false);
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    fn parse_if_block(&mut self, context: BodyContext) {
        self.start(SyntaxKind::IfBlock);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::IfKeyword);
        self.eat_horizontal_whitespace();
        self.parse_expression();
        self.eat_horizontal_whitespace();
        self.start(SyntaxKind::IfBranch);
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_context_body(context);
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
        self.eat_expression_layout();
        if self.at(SyntaxKind::ElseKeyword) {
            self.start(SyntaxKind::ElseBranch);
            self.bump();
            self.eat_horizontal_whitespace();
            if self.expect(SyntaxKind::LeftBrace) {
                self.parse_context_body(context);
                self.expect(SyntaxKind::RightBrace);
            }
            self.finish();
        }
        self.finish();
    }

    fn parse_for_block(&mut self, context: BodyContext) {
        self.start(SyntaxKind::ForBlock);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::ForKeyword);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::InKeyword);
        self.eat_horizontal_whitespace();
        self.parse_expression();
        self.eat_horizontal_whitespace();
        self.start(SyntaxKind::ForBody);
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_context_body(context);
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
        self.finish();
    }
    fn parse_match_block(&mut self, context: BodyContext) {
        self.start(SyntaxKind::MatchBlock);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::MatchKeyword);
        self.eat_horizontal_whitespace();
        self.parse_expression();
        self.eat_horizontal_whitespace();
        if self.expect(SyntaxKind::LeftBrace) {
            self.eat_expression_layout();
            while !self.at_end() && !self.at(SyntaxKind::RightBrace) {
                self.start(SyntaxKind::MatchArm);
                self.parse_match_pattern();
                self.eat_horizontal_whitespace();
                self.expect(SyntaxKind::FatArrow);
                self.eat_horizontal_whitespace();
                if self.expect(SyntaxKind::LeftBrace) {
                    self.parse_context_body(context);
                    self.expect(SyntaxKind::RightBrace);
                }
                self.finish();
                self.eat_expression_layout();
                if self.at(SyntaxKind::Comma) {
                    self.bump();
                    self.eat_expression_layout();
                }
            }
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    fn parse_block_call(&mut self) {
        self.start(SyntaxKind::BlockCall);
        self.eat_horizontal_whitespace();
        self.parse_call_expression();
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
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftBrace) {
            self.bump();
            self.parse_table_body();
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    fn parse_table_body(&mut self) {
        loop {
            match self.markup_line() {
                MarkupLine::Header => self.parse_table_header(),
                MarkupLine::Row => self.parse_table_row(),
                MarkupLine::If => self.parse_if_block(BodyContext::Table),
                MarkupLine::For => self.parse_for_block(BodyContext::Table),
                MarkupLine::Match => self.parse_match_block(BodyContext::Table),
                MarkupLine::Comment | MarkupLine::Blank => self.consume_layout_line(),
                MarkupLine::CloseDocument => {
                    self.eat_horizontal_whitespace();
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
    }

    fn parse_table_header(&mut self) {
        self.start(SyntaxKind::TableHeader);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::HeaderKeyword);
        self.parse_table_row_tail();
        self.finish();
    }

    fn parse_table_row(&mut self) {
        self.start(SyntaxKind::TableRow);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::RowKeyword);
        self.parse_table_row_tail();
        self.finish();
    }

    fn parse_table_row_tail(&mut self) {
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_horizontal_whitespace();
        }
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_table_row_body();
            self.expect(SyntaxKind::RightBrace);
        }
    }

    fn parse_table_row_body(&mut self) {
        loop {
            match self.markup_line() {
                MarkupLine::Cell => self.parse_table_cell(),
                MarkupLine::If => self.parse_if_block(BodyContext::TableRow),
                MarkupLine::For => self.parse_for_block(BodyContext::TableRow),
                MarkupLine::Match => self.parse_match_block(BodyContext::TableRow),
                MarkupLine::Comment | MarkupLine::Blank => self.consume_layout_line(),
                MarkupLine::CloseDocument => {
                    self.eat_horizontal_whitespace();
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
    }

    fn parse_table_cell(&mut self) {
        self.start(SyntaxKind::TableCell);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::CellKeyword);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_horizontal_whitespace();
        }
        if self.at(SyntaxKind::LeftBracket) {
            self.bump();
            self.parse_inline_sequence(SyntaxKind::RightBracket);
            self.expect(SyntaxKind::RightBracket);
        } else if self.at(SyntaxKind::LeftBrace) {
            self.bump();
            self.parse_document_body(true, false, false);
            self.expect(SyntaxKind::RightBrace);
        } else {
            self.expected(SyntaxKind::LeftBracket);
        }
        self.finish();
    }

    fn parse_context_body(&mut self, context: BodyContext) {
        match context {
            BodyContext::Document => self.parse_document_body(true, false, false),
            BodyContext::Table => self.parse_table_body(),
            BodyContext::TableRow => self.parse_table_row_body(),
        }
    }

    fn parse_image(&mut self) {
        self.start(SyntaxKind::Image);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::ImageKeyword);
        self.eat_horizontal_whitespace();
        self.parse_argument_list();
        self.finish();
    }

    fn parse_textbox(&mut self) {
        self.start(SyntaxKind::Textbox);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::TextboxKeyword);
        self.eat_horizontal_whitespace();
        self.parse_argument_list();
        self.eat_horizontal_whitespace();
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_document_body(true, false, false);
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    fn parse_content_control_block(&mut self) {
        self.start(SyntaxKind::ContentControl);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::ContentControlKeyword);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_horizontal_whitespace();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_document_body(true, false, false);
            self.expect(SyntaxKind::RightBrace);
        }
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
