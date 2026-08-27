use super::*;

impl<'source, 'tokens> Parser<'source, 'tokens> {
    pub(super) fn parse_metadata(&mut self) {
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
    pub(super) fn parse_theme(&mut self) {
        self.start(SyntaxKind::Theme);
        self.expect(SyntaxKind::ThemeKeyword);
        self.eat_horizontal_whitespace();
        self.parse_property_block(SyntaxKind::ThemeProperty);
        self.finish();
    }

    pub(super) fn parse_style(&mut self) {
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

    pub(super) fn parse_data_store(&mut self) {
        self.start(SyntaxKind::DataStore);
        self.expect(SyntaxKind::DataStoreKeyword);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        self.parse_property_block(SyntaxKind::DataStoreProperty);
        self.finish();
    }

    pub(super) fn parse_params(&mut self) {
        self.start(SyntaxKind::Params);
        self.expect(SyntaxKind::ParamsKeyword);
        self.eat_horizontal_whitespace();
        if !self.expect(SyntaxKind::LeftBrace) {
            self.finish();
            return;
        }
        self.eat_expression_layout();
        while !self.at_end() && !self.at(SyntaxKind::RightBrace) {
            if self.at(SyntaxKind::Identifier) {
                self.start(SyntaxKind::ParamProperty);
                self.bump();
                self.eat_expression_layout();
                self.expect(SyntaxKind::Colon);
                self.eat_expression_layout();
                self.parse_type_expression();
                self.eat_expression_layout();
                if self.at(SyntaxKind::Equals) {
                    self.bump();
                    self.eat_expression_layout();
                    self.parse_expression();
                }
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

    pub(super) fn parse_enum_declaration(&mut self) {
        self.start(SyntaxKind::EnumDeclaration);
        self.expect(SyntaxKind::EnumKeyword);
        self.eat_expression_layout();
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        if self.expect(SyntaxKind::LeftBrace) {
            self.eat_expression_layout();
            while !self.at_end() && !self.at(SyntaxKind::RightBrace) {
                self.start(SyntaxKind::EnumVariant);
                self.expect(SyntaxKind::Identifier);
                self.finish();
                self.eat_expression_layout();
                if self.at(SyntaxKind::Comma) {
                    self.bump();
                    self.eat_expression_layout();
                } else if !self.at_end() && !self.at(SyntaxKind::RightBrace) {
                    self.unexpected_current();
                    self.bump();
                    self.eat_expression_layout();
                }
            }
            self.expect(SyntaxKind::RightBrace);
        }
        self.finish();
    }

    pub(super) fn parse_let(&mut self) {
        self.start(SyntaxKind::LetDeclaration);
        self.expect(SyntaxKind::LetKeyword);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::Identifier);
        self.eat_horizontal_whitespace();
        self.expect(SyntaxKind::Equals);
        self.eat_horizontal_whitespace();
        self.parse_expression();
        self.finish();
    }

    pub(super) fn parse_function_declaration(&mut self) {
        self.start(SyntaxKind::FunctionDeclaration);
        self.expect(SyntaxKind::FnKeyword);
        self.eat_expression_layout();
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        self.parse_callable_parameters();
        self.eat_expression_layout();
        self.expect(SyntaxKind::Arrow);
        self.eat_expression_layout();
        self.parse_type_expression();
        self.eat_expression_layout();
        self.expect(SyntaxKind::Equals);
        self.eat_expression_layout();
        self.parse_expression();
        self.finish();
    }

    pub(super) fn parse_component_declaration(&mut self) {
        self.start(SyntaxKind::ComponentDeclaration);
        self.expect(SyntaxKind::ComponentKeyword);
        self.eat_expression_layout();
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        self.parse_callable_parameters();
        self.eat_expression_layout();
        self.expect(SyntaxKind::Arrow);
        self.eat_expression_layout();
        if self.at(SyntaxKind::BlocksKeyword) {
            self.bump();
            self.eat_expression_layout();
            if self.expect(SyntaxKind::LeftBrace) {
                self.parse_document_body(true, false, false);
                self.expect(SyntaxKind::RightBrace);
            }
        } else if self.at(SyntaxKind::InlineKeyword) {
            self.bump();
            self.eat_expression_layout();
            if self.expect(SyntaxKind::LeftBracket) {
                self.parse_inline_sequence(SyntaxKind::RightBracket);
                self.expect(SyntaxKind::RightBracket);
            }
        } else {
            self.expected(SyntaxKind::BlocksKeyword);
            if !self.at_end() {
                self.bump();
            }
        }
        self.finish();
    }

    fn parse_callable_parameters(&mut self) {
        if !self.expect(SyntaxKind::LeftParen) {
            return;
        }
        self.eat_expression_layout();
        while !self.at_end() && !self.at(SyntaxKind::RightParen) {
            self.start(SyntaxKind::CallableParameter);
            self.expect(SyntaxKind::Identifier);
            self.eat_expression_layout();
            self.expect(SyntaxKind::Colon);
            self.eat_expression_layout();
            self.parse_type_expression();
            self.eat_expression_layout();
            if self.at(SyntaxKind::Equals) {
                self.bump();
                self.eat_expression_layout();
                self.parse_expression();
            }
            self.finish();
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
    }

    pub(super) fn parse_type_expression(&mut self) {
        self.start(SyntaxKind::TypeExpression);
        let collection = self
            .tokens
            .get(self.position)
            .copied()
            .filter(|token| token.kind() == SyntaxKind::Identifier)
            .map(|token| token.text(self.source))
            .filter(|name| matches!(*name, "list" | "option"));
        if collection.is_some() {
            self.bump();
            self.eat_expression_layout();
            self.expect(SyntaxKind::Less);
            self.eat_expression_layout();
            self.parse_type_expression();
            self.eat_expression_layout();
            self.expect(SyntaxKind::Greater);
        } else if self.at(SyntaxKind::LeftBrace) {
            self.bump();
            self.eat_expression_layout();
            while !self.at_end() && !self.at(SyntaxKind::RightBrace) {
                self.start(SyntaxKind::TypeField);
                self.expect(SyntaxKind::Identifier);
                self.eat_expression_layout();
                self.expect(SyntaxKind::Colon);
                self.eat_expression_layout();
                self.parse_type_expression();
                self.finish();
                self.eat_expression_layout();
                if self.at(SyntaxKind::Comma) {
                    self.bump();
                    self.eat_expression_layout();
                } else if !self.at_end() && !self.at(SyntaxKind::RightBrace) {
                    self.unexpected_current();
                    self.bump();
                    self.eat_expression_layout();
                }
            }
            self.expect(SyntaxKind::RightBrace);
        } else {
            self.expect(SyntaxKind::Identifier);
        }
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
}
