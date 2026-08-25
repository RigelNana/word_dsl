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
