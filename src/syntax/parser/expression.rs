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
            if self.current_is_named_argument() {
                self.parse_named_argument();
            } else {
                self.start(SyntaxKind::PositionalArgument);
                self.parse_expression();
                self.finish();
            }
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

    fn current_is_named_argument(&self) -> bool {
        self.current_kind() == Some(SyntaxKind::Identifier)
            && self.kind_after_expression_layout(self.position + 1) == Some(SyntaxKind::Colon)
    }

    pub(super) fn parse_expression(&mut self) {
        self.start(SyntaxKind::Expression);
        self.parse_expression_operand();
        loop {
            if !self
                .kind_after_expression_layout(self.position)
                .is_some_and(Self::is_binary_operator)
            {
                break;
            }
            self.eat_expression_layout();
            self.bump();
            self.eat_expression_layout();
            self.parse_expression_operand();
        }
        self.finish();
    }

    fn parse_expression_operand(&mut self) {
        if matches!(
            self.current_kind(),
            Some(SyntaxKind::Minus | SyntaxKind::Bang)
        ) {
            self.bump();
            self.eat_expression_layout();
            self.parse_expression_operand();
            return;
        }
        match self.current_kind() {
            Some(SyntaxKind::IfKeyword) => self.parse_if_expression(),
            Some(SyntaxKind::MatchKeyword) => self.parse_match_expression(),
            Some(SyntaxKind::LeftBracket) => self.parse_list_expression(),
            Some(SyntaxKind::LeftBrace) => self.parse_record_expression(),
            Some(SyntaxKind::LeftParen) => {
                self.bump();
                self.eat_expression_layout();
                self.parse_expression();
                self.eat_expression_layout();
                self.expect(SyntaxKind::RightParen);
            }
            Some(SyntaxKind::Dot) => self.parse_dot_variant_expression(),
            Some(SyntaxKind::IntegerLiteral)
                if self.kind_after_expression_layout(self.position + 1)
                    == Some(SyntaxKind::RangeInclusive) =>
            {
                self.parse_integer_range_expression();
            }
            Some(SyntaxKind::Identifier) if self.is_call_expression_at(self.position) => {
                self.parse_call_expression();
            }
            Some(SyntaxKind::Identifier)
                if matches!(
                    self.kind_after_expression_layout(self.position + 1),
                    Some(SyntaxKind::Dot | SyntaxKind::OptionalDot)
                ) =>
            {
                self.parse_qualified_name_expression();
            }
            Some(
                SyntaxKind::StringLiteral
                | SyntaxKind::ColorLiteral
                | SyntaxKind::LengthLiteral
                | SyntaxKind::IntegerLiteral
                | SyntaxKind::DecimalLiteral
                | SyntaxKind::Identifier
                | SyntaxKind::NoneKeyword,
            ) => self.bump(),
            _ => {
                self.expected(SyntaxKind::Expression);
                if !self.at_end()
                    && !matches!(
                        self.current_kind(),
                        Some(
                            SyntaxKind::Comma
                                | SyntaxKind::RightBracket
                                | SyntaxKind::RightParen
                                | SyntaxKind::RightBrace
                                | SyntaxKind::PreambleFence
                                | SyntaxKind::Newline
                        )
                    )
                {
                    self.bump();
                }
            }
        }
    }

    fn parse_dot_variant_expression(&mut self) {
        self.start(SyntaxKind::DotVariantExpression);
        self.expect(SyntaxKind::Dot);
        self.expect_variant_name();
        self.finish();
    }

    pub(super) fn parse_call_expression(&mut self) {
        self.start(SyntaxKind::CallExpression);
        if self.at(SyntaxKind::Identifier)
            && self.kind_after_expression_layout(self.position + 1) == Some(SyntaxKind::Dot)
        {
            self.parse_qualified_name_expression();
        } else {
            self.expect(SyntaxKind::Identifier);
        }
        self.eat_expression_layout();
        self.parse_argument_list();
        self.finish();
    }

    fn parse_if_expression(&mut self) {
        self.start(SyntaxKind::IfExpression);
        self.expect(SyntaxKind::IfKeyword);
        self.eat_expression_layout();
        self.parse_expression();
        self.eat_expression_layout();
        if self.expect(SyntaxKind::LeftBrace) {
            self.eat_expression_layout();
            self.parse_expression();
            self.eat_expression_layout();
            self.expect(SyntaxKind::RightBrace);
        }
        self.eat_expression_layout();
        self.expect(SyntaxKind::ElseKeyword);
        self.eat_expression_layout();
        if self.at(SyntaxKind::IfKeyword) {
            self.parse_expression();
        } else if self.expect(SyntaxKind::LeftBrace) {
            self.eat_expression_layout();
            self.parse_expression();
            self.eat_expression_layout();
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    fn parse_match_expression(&mut self) {
        self.start(SyntaxKind::MatchExpression);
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
                self.parse_expression();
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

    pub(super) fn parse_match_pattern(&mut self) {
        self.start(SyntaxKind::MatchPattern);
        match self.current_kind() {
            Some(SyntaxKind::Dot) => {
                self.bump();
                self.expect_variant_name();
            }
            Some(SyntaxKind::Identifier)
                if self.kind_after_expression_layout(self.position + 1)
                    == Some(SyntaxKind::Dot) =>
            {
                self.expect(SyntaxKind::Identifier);
                while self.kind_after_expression_layout(self.position) == Some(SyntaxKind::Dot) {
                    self.eat_expression_layout();
                    self.expect(SyntaxKind::Dot);
                    self.eat_expression_layout();
                    self.expect_variant_name();
                }
            }
            Some(SyntaxKind::Identifier | SyntaxKind::NoneKeyword | SyntaxKind::Underscore) => {
                self.bump();
            }
            _ => {
                self.expected(SyntaxKind::MatchPattern);
                if !self.at_end() && !self.at(SyntaxKind::FatArrow) {
                    self.bump();
                }
            }
        }
        self.finish();
    }

    const fn is_binary_operator(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            SyntaxKind::Plus
                | SyntaxKind::Asterisk
                | SyntaxKind::AmpAmp
                | SyntaxKind::PipePipe
                | SyntaxKind::EqEq
                | SyntaxKind::NotEq
                | SyntaxKind::Less
                | SyntaxKind::LessEq
                | SyntaxKind::Greater
                | SyntaxKind::GreaterEq
                | SyntaxKind::Coalesce
        )
    }

    pub(super) fn parse_qualified_name_expression(&mut self) {
        self.start(SyntaxKind::QualifiedNameExpression);
        self.expect(SyntaxKind::Identifier);
        while matches!(
            self.kind_after_expression_layout(self.position),
            Some(SyntaxKind::Dot | SyntaxKind::OptionalDot)
        ) {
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
        if self.at(SyntaxKind::RightBracket) {
            self.bump();
            self.finish();
            return;
        }
        if self.looks_like_list_comprehension() {
            self.start(SyntaxKind::ListComprehensionExpression);
            self.parse_expression();
            self.eat_expression_layout();
            self.expect(SyntaxKind::ForKeyword);
            self.eat_expression_layout();
            self.expect(SyntaxKind::Identifier);
            self.eat_expression_layout();
            self.expect(SyntaxKind::InKeyword);
            self.eat_expression_layout();
            self.parse_expression();
            self.eat_expression_layout();
            if self.at(SyntaxKind::IfKeyword) {
                self.bump();
                self.eat_expression_layout();
                self.parse_expression();
                self.eat_expression_layout();
            }
            self.finish();
        } else {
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
        }
        self.expect(SyntaxKind::RightBracket);
        self.finish();
    }

    fn looks_like_list_comprehension(&self) -> bool {
        let mut brackets = 1_u32;
        let mut parentheses = 0_u32;
        let mut braces = 0_u32;
        for token in &self.tokens[self.position..] {
            match token.kind() {
                SyntaxKind::LeftBracket => brackets += 1,
                SyntaxKind::RightBracket if brackets == 1 => return false,
                SyntaxKind::RightBracket => brackets -= 1,
                SyntaxKind::LeftParen => parentheses += 1,
                SyntaxKind::RightParen => parentheses = parentheses.saturating_sub(1),
                SyntaxKind::LeftBrace => braces += 1,
                SyntaxKind::RightBrace => braces = braces.saturating_sub(1),
                SyntaxKind::ForKeyword if brackets == 1 && parentheses == 0 && braces == 0 => {
                    return true;
                }
                SyntaxKind::Comma if brackets == 1 && parentheses == 0 && braces == 0 => {
                    return false;
                }
                _ => {}
            }
        }
        false
    }

    fn parse_record_expression(&mut self) {
        self.start(SyntaxKind::RecordExpression);
        self.expect(SyntaxKind::LeftBrace);
        self.eat_expression_layout();
        while !self.at_end() && !self.at(SyntaxKind::RightBrace) {
            self.parse_named_argument();
            let saw_newline = self.eat_expression_layout_tracking_newline();
            if self.at(SyntaxKind::Comma) {
                self.bump();
                self.eat_expression_layout();
            } else if !saw_newline && !self.at_end() && !self.at(SyntaxKind::RightBrace) {
                self.unexpected_current();
                self.bump();
                self.eat_expression_layout();
            }
        }
        self.expect(SyntaxKind::RightBrace);
        self.finish();
    }
}
