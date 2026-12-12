use super::*;

impl<'source, 'tokens> Parser<'source, 'tokens> {
    pub(super) fn parse_preamble(&mut self) {
        self.start(SyntaxKind::Preamble);
        self.expect(SyntaxKind::PreambleFence);
        self.eat_root_layout();
        while !self.at_end() && !self.at(SyntaxKind::PreambleFence) {
            if self.at_identifier_text("import") {
                self.parse_import();
            } else if self.at_identifier_text("preset") {
                self.parse_preset();
            } else if self.at_identifier_text("bibliography") {
                self.parse_bibliography_decl();
            } else if self.at_identifier_text("metadata") {
                self.parse_metadata();
            } else if self.at_identifier_text("settings") {
                self.parse_settings();
            } else if self.at_identifier_text("theme") {
                self.parse_theme();
            } else if self.at_identifier_text("style") {
                self.parse_style();
            } else if self.at_identifier_text("data_store") {
                self.parse_data_store();
            } else if self.at_identifier_text("numbering") {
                self.parse_numbering();
            } else if self.at_identifier_text("params") {
                self.parse_params();
            } else if self.at_identifier_text("enum") {
                self.parse_enum_declaration();
            } else if self.at_identifier_text("let") {
                self.parse_let();
            } else if self.at_identifier_text("fn") {
                self.parse_function_declaration();
            } else if self.at_identifier_text("component") {
                self.parse_component_declaration();
            } else {
                self.unexpected_current();
                self.bump();
            }
            self.eat_root_layout();
        }
        self.expect(SyntaxKind::PreambleFence);
        self.finish();
    }

    fn parse_import(&mut self) {
        self.start(SyntaxKind::Import);
        self.bump();
        self.eat_expression_layout();
        self.expect(SyntaxKind::StringLiteral);
        self.eat_expression_layout();
        if self.at_identifier_text("as") {
            self.bump();
            self.eat_expression_layout();
            self.expect(SyntaxKind::Identifier);
        } else {
            self.expected(SyntaxKind::Identifier);
        }
        self.finish();
    }

    fn parse_preset(&mut self) {
        self.start(SyntaxKind::Preset);
        self.bump();
        self.eat_expression_layout();
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        self.expect(SyntaxKind::Colon);
        self.eat_expression_layout();
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        self.parse_property_block(SyntaxKind::PresetProperty);
        self.finish();
    }

    fn parse_bibliography_decl(&mut self) {
        self.start(SyntaxKind::Bibliography);
        self.bump();
        self.eat_expression_layout();
        if self.at(SyntaxKind::StringLiteral) {
            self.bump();
        } else if self.at(SyntaxKind::LeftBrace) {
            self.parse_property_block(SyntaxKind::BibliographyProperty);
        } else {
            self.expected_description("string literal or `{`");
        }
        self.finish();
    }

    pub(super) fn parse_metadata(&mut self) {
        self.start(SyntaxKind::Metadata);
        self.bump();
        self.eat_expression_layout();
        self.parse_property_block(SyntaxKind::MetadataProperty);
        self.finish();
    }

    pub(super) fn parse_settings(&mut self) {
        self.start(SyntaxKind::Settings);
        self.bump();
        self.eat_expression_layout();
        self.parse_property_block(SyntaxKind::SettingsProperty);
        self.finish();
    }

    pub(super) fn parse_theme(&mut self) {
        self.start(SyntaxKind::Theme);
        self.bump();
        self.eat_expression_layout();
        self.parse_property_block(SyntaxKind::ThemeProperty);
        self.finish();
    }

    pub(super) fn parse_style(&mut self) {
        self.start(SyntaxKind::Style);
        self.bump();
        self.eat_expression_layout();
        if self.at(SyntaxKind::Identifier)
            && self.kind_after_expression_layout(self.position + 1) == Some(SyntaxKind::Dot)
        {
            self.start(SyntaxKind::QualifiedNameExpression);
            self.bump();
            while self.kind_after_expression_layout(self.position) == Some(SyntaxKind::Dot) {
                self.eat_expression_layout();
                self.bump();
                self.eat_expression_layout();
                self.expect(SyntaxKind::Identifier);
            }
            self.finish();
        } else if self.at(SyntaxKind::Identifier)
            && self.kind_after_expression_layout(self.position + 1) == Some(SyntaxKind::Dot)
        {
            self.parse_qualified_name_expression();
        } else {
            self.expect(SyntaxKind::Identifier);
        }
        self.eat_expression_layout();
        self.expect(SyntaxKind::Colon);
        self.eat_expression_layout();
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        self.parse_property_block(SyntaxKind::StyleProperty);
        self.finish();
    }

    pub(super) fn parse_data_store(&mut self) {
        self.start(SyntaxKind::DataStore);
        self.bump();
        self.eat_expression_layout();
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        self.parse_property_block(SyntaxKind::DataStoreProperty);
        self.finish();
    }

    pub(super) fn parse_numbering(&mut self) {
        self.start(SyntaxKind::Numbering);
        self.bump();
        self.eat_expression_layout();
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        self.parse_property_block(SyntaxKind::NumberingProperty);
        self.finish();
    }

    pub(super) fn parse_params(&mut self) {
        self.start(SyntaxKind::Params);
        self.bump();
        self.eat_expression_layout();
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

    pub(super) fn parse_enum_declaration(&mut self) {
        self.start(SyntaxKind::EnumDeclaration);
        self.bump();
        self.eat_expression_layout();
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        if self.expect(SyntaxKind::LeftBrace) {
            self.eat_expression_layout();
            while !self.at_end() && !self.at(SyntaxKind::RightBrace) {
                self.start(SyntaxKind::EnumVariant);
                self.expect(SyntaxKind::Identifier);
                self.finish();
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
        }
        self.finish();
    }

    pub(super) fn parse_let(&mut self) {
        self.start(SyntaxKind::LetDeclaration);
        self.bump();
        self.eat_expression_layout();
        self.expect(SyntaxKind::Identifier);
        self.eat_expression_layout();
        self.expect(SyntaxKind::Equals);
        self.eat_expression_layout();
        self.parse_expression();
        self.finish();
    }

    pub(super) fn parse_function_declaration(&mut self) {
        self.start(SyntaxKind::FunctionDeclaration);
        self.bump();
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
        self.bump();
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
                self.parse_document_body(true, true, true);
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
        } else if self.at(SyntaxKind::Identifier)
            && self.kind_after_expression_layout(self.position + 1) == Some(SyntaxKind::Dot)
        {
            self.parse_qualified_name_expression();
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
    }
}
