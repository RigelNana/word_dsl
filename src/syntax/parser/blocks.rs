use super::*;

impl<'source, 'tokens> Parser<'source, 'tokens> {
    pub(super) fn parse_explicit_document(&mut self) {
        self.start(SyntaxKind::Document);
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_document_body(true, true, false);
            self.expect(SyntaxKind::RightBrace);
        }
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
                MarkupLine::ProseScope => self.parse_prose_scope(),
                MarkupLine::Heading => self.parse_heading(),
                MarkupLine::UnorderedListItem | MarkupLine::OrderedListItem => {
                    self.parse_markdown_list();
                }
                MarkupLine::Toc => self.parse_toc(),
                MarkupLine::Caption => self.parse_caption(),
                MarkupLine::Bibliography => self.parse_bibliography_block(),
                MarkupLine::Break => self.parse_break_block(),
                MarkupLine::List => self.parse_explicit_list(),
                MarkupLine::Table => self.parse_table(),
                MarkupLine::Image => self.parse_image(),
                MarkupLine::Textbox => self.parse_textbox(),
                MarkupLine::Math => self.parse_math_block(),
                MarkupLine::Code => self.parse_code_block(),
                MarkupLine::ContentControl => self.parse_content_control_block(),
                MarkupLine::If => self.parse_if_block(BodyContext::Document),
                MarkupLine::For => self.parse_for_block(BodyContext::Document),
                MarkupLine::Match => self.parse_match_block(BodyContext::Document),
                MarkupLine::Call => self.parse_block_call(),
                MarkupLine::Include => self.parse_include_directive(),
                MarkupLine::Children => self.parse_children_directive(),
                MarkupLine::Comment | MarkupLine::Blank => self.consume_layout_line(),
                MarkupLine::CloseBlock if explicit => {
                    self.eat_horizontal_whitespace();
                    break;
                }
                MarkupLine::End => break,
                MarkupLine::CloseBlock
                | MarkupLine::Item
                | MarkupLine::TableHeader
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
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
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

    fn parse_if_block(&mut self, context: BodyContext) {
        self.start(SyntaxKind::IfBlock);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::IfKeyword);
        self.eat_expression_layout();
        self.parse_expression();
        self.eat_expression_layout();
        self.start(SyntaxKind::IfBranch);
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_context_body(context);
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
        if self.has_else_directive_ahead() {
            self.eat_expression_layout();
            self.start(SyntaxKind::ElseBranch);
            self.expect(SyntaxKind::At);
            self.expect(SyntaxKind::ElseKeyword);
            self.eat_horizontal_whitespace();
            if self.expect(SyntaxKind::LeftBrace) {
                self.parse_context_body(context);
                self.expect(SyntaxKind::RightBrace);
            }
            self.finish();
        }
        self.finish();
    }

    fn has_else_directive_ahead(&self) -> bool {
        let mut cursor = self.position;
        while self
            .tokens
            .get(cursor)
            .map(|token| token.kind())
            .is_some_and(Self::is_root_layout)
        {
            cursor += 1;
        }
        matches!(
            self.tokens.get(cursor..cursor + 2),
            Some([at, else_kw])
                if at.kind() == SyntaxKind::At && else_kw.kind() == SyntaxKind::ElseKeyword
        )
    }

    fn parse_for_block(&mut self, context: BodyContext) {
        self.start(SyntaxKind::ForBlock);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::ForKeyword);
        self.eat_expression_layout();
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        self.expect(SyntaxKind::InKeyword);
        self.eat_expression_layout();
        self.parse_expression();
        self.eat_expression_layout();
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
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::MatchKeyword);
        self.eat_expression_layout();
        self.parse_expression();
        self.eat_expression_layout();
        if self.expect(SyntaxKind::LeftBrace) {
            self.eat_expression_layout();
            while !self.at_end() && !self.at(SyntaxKind::RightBrace) {
                self.start(SyntaxKind::MatchArm);
                self.parse_match_pattern();
                self.eat_expression_layout();
                self.expect(SyntaxKind::FatArrow);
                self.eat_expression_layout();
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
        self.expect(SyntaxKind::At);
        self.parse_block_call_expression();
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftBrace) {
            self.start(SyntaxKind::BlockCallBody);
            self.bump();
            self.parse_document_body(true, true, true);
            self.expect(SyntaxKind::RightBrace);
            self.finish();
        }
        self.finish();
    }

    fn parse_block_call_expression(&mut self) {
        self.start(SyntaxKind::CallExpression);
        if self.at(SyntaxKind::Identifier)
            && self.kind_after_expression_layout(self.position + 1) == Some(SyntaxKind::Dot)
        {
            self.parse_qualified_name_expression();
        } else {
            self.expect(SyntaxKind::Identifier);
        }
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        } else if !self.at(SyntaxKind::LeftBrace) {
            self.expected(SyntaxKind::LeftParen);
        }
        self.finish();
    }

    fn parse_include_directive(&mut self) {
        self.start(SyntaxKind::IncludeDirective);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        } else if self.at(SyntaxKind::StringLiteral) {
            self.bump();
        } else {
            self.expected(SyntaxKind::StringLiteral);
        }
        self.finish();
    }

    fn parse_children_directive(&mut self) {
        self.start(SyntaxKind::ChildrenDirective);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.finish();
    }

    fn parse_paragraph(&mut self) {
        self.start(SyntaxKind::Paragraph);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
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
                self.parse_required_inline_sequence(SyntaxKind::RightBracket);
                self.expect(SyntaxKind::RightBracket);
            }
        }
        self.finish();
    }

    fn parse_table(&mut self) {
        self.start(SyntaxKind::Table);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_table_body();
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    fn parse_table_body(&mut self) {
        loop {
            match self.markup_line() {
                MarkupLine::TableHeader => self.parse_table_header(),
                MarkupLine::Row => self.parse_table_row(),
                MarkupLine::If => self.parse_if_block(BodyContext::Table),
                MarkupLine::For => self.parse_for_block(BodyContext::Table),
                MarkupLine::Match => self.parse_match_block(BodyContext::Table),
                MarkupLine::Comment | MarkupLine::Blank => self.consume_layout_line(),
                MarkupLine::CloseBlock => {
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
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.parse_table_row_tail();
        self.finish();
    }

    fn parse_table_row(&mut self) {
        self.start(SyntaxKind::TableRow);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.parse_table_row_tail();
        self.finish();
    }

    fn parse_table_row_tail(&mut self) {
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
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
                MarkupLine::CloseBlock => {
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
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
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
            BodyContext::List => {
                let _ = self.parse_list_body();
            }
            BodyContext::Table => self.parse_table_body(),
            BodyContext::TableRow => self.parse_table_row_body(),
        }
    }

    fn parse_image(&mut self) {
        self.start(SyntaxKind::Image);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        self.parse_argument_list();
        self.finish();
    }

    fn parse_prose_scope(&mut self) {
        self.start(SyntaxKind::ProseScope);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_document_body(true, false, false);
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    fn parse_textbox(&mut self) {
        self.start(SyntaxKind::Textbox);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
        } else {
            self.expected(SyntaxKind::LeftParen);
        }
        if self.expect(SyntaxKind::LeftBrace) {
            self.parse_document_body(true, false, false);
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    fn parse_content_control_block(&mut self) {
        self.start(SyntaxKind::ContentControl);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.expect(SyntaxKind::Dot);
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

    fn parse_markdown_list(&mut self) {
        let base_indent = self.leading_indent_columns();
        self.parse_markdown_list_at(base_indent);
    }

    fn parse_markdown_list_at(&mut self, base_indent: usize) {
        let ordered = self.markup_line() == MarkupLine::OrderedListItem;
        let expected_line = if ordered {
            MarkupLine::OrderedListItem
        } else {
            MarkupLine::UnorderedListItem
        };
        self.start(SyntaxKind::List);
        loop {
            let line = self.markup_line();
            if !matches!(
                line,
                MarkupLine::UnorderedListItem | MarkupLine::OrderedListItem
            ) {
                break;
            }
            let indent = self.leading_indent_columns();
            if indent < base_indent {
                break;
            }
            if indent > base_indent {
                self.parse_markdown_list_at(indent);
            } else if line == expected_line {
                self.parse_markdown_list_item(ordered);
            } else {
                break;
            }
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
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
        }
        if !self.expect(SyntaxKind::LeftBrace) {
            self.finish();
            return;
        }

        let entry_count = self.parse_list_body();
        if entry_count == 0 && self.at(SyntaxKind::RightBrace) {
            self.expected_description("list item");
        }
        self.expect(SyntaxKind::RightBrace);
        self.finish();
    }

    fn parse_list_body(&mut self) -> usize {
        let mut entry_count = 0;
        loop {
            match self.markup_line() {
                MarkupLine::Item => {
                    self.parse_explicit_list_item();
                    entry_count += 1;
                }
                MarkupLine::List => {
                    self.parse_explicit_list();
                    entry_count += 1;
                }
                MarkupLine::If => {
                    self.parse_if_block(BodyContext::List);
                    entry_count += 1;
                }
                MarkupLine::For => {
                    self.parse_for_block(BodyContext::List);
                    entry_count += 1;
                }
                MarkupLine::Match => {
                    self.parse_match_block(BodyContext::List);
                    entry_count += 1;
                }
                MarkupLine::Comment | MarkupLine::Blank => self.consume_layout_line(),
                MarkupLine::CloseBlock => {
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
        entry_count
    }

    fn parse_explicit_list_item(&mut self) {
        self.start(SyntaxKind::ListItem);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftBrace) {
            self.bump();
            self.parse_document_body(true, false, false);
            self.expect(SyntaxKind::RightBrace);
        } else if self.expect(SyntaxKind::LeftBracket) {
            self.parse_required_inline_sequence(SyntaxKind::RightBracket);
            self.expect(SyntaxKind::RightBracket);
        }
        self.finish();
    }

    fn parse_toc(&mut self) {
        self.start(SyntaxKind::Toc);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.expect(SyntaxKind::Dot);
        let directive = self
            .tokens
            .get(self.position)
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .map(|token| token.text(self.source))
            .unwrap_or("");
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        } else if directive == "toc" || directive == "list_of" {
            self.expected(SyntaxKind::LeftParen);
        }
        self.finish();
    }

    fn parse_caption(&mut self) {
        self.start(SyntaxKind::Caption);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
            self.eat_expression_layout();
        }
        if !self.expect(SyntaxKind::LeftBracket) {
            self.finish();
            return;
        }
        self.parse_inline_sequence(SyntaxKind::RightBracket);
        self.expect(SyntaxKind::RightBracket);
        self.finish();
    }

    fn parse_bibliography_block(&mut self) {
        self.start(SyntaxKind::BibliographyBlock);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        }
        self.finish();
    }

    fn parse_break_block(&mut self) {
        self.start(SyntaxKind::BreakBlock);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::At);
        self.expect(SyntaxKind::Identifier);
        if self.at(SyntaxKind::LeftParen) {
            self.parse_argument_list();
        }
        self.finish();
    }

    fn parse_math_block(&mut self) {
        self.start(SyntaxKind::MathBlock);
        self.eat_horizontal_whitespace();
        if self.at(SyntaxKind::DoubleDollar) {
            self.bump();
            if self.at(SyntaxKind::MathContent) {
                self.bump();
            }
            self.expect(SyntaxKind::DoubleDollar);
            self.finish();
            return;
        }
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
        if self.at(SyntaxKind::LeftBrace) {
            self.bump();
            if self.at(SyntaxKind::MathContent) {
                self.bump();
            }
            self.expect(SyntaxKind::RightBrace);
        } else if !has_args {
            self.expected(SyntaxKind::LeftBrace);
        }
        self.finish();
    }

    fn parse_code_block(&mut self) {
        self.start(SyntaxKind::CodeBlock);
        self.eat_horizontal_whitespace();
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
        if self.at(SyntaxKind::LeftBrace) {
            self.bump();
            if self.at(SyntaxKind::CodeContent) {
                self.bump();
            }
            self.expect(SyntaxKind::RightBrace);
        } else if !has_args {
            self.expected(SyntaxKind::LeftBrace);
        }
        self.finish();
    }
}
