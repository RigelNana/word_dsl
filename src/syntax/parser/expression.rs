use super::*;

impl<'source, 'tokens> Parser<'source, 'tokens> {
    pub(super) fn parse_argument_list(&mut self) {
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

    pub(super) fn parse_expression(&mut self) {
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
}
