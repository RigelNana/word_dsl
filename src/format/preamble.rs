use rowan::NodeOrToken;

use crate::syntax::{SyntaxKind, SyntaxNode};

use super::{FormatWriter, INDENT_WIDTH, MAX_LINE_WIDTH};

impl FormatWriter {
    pub(super) fn format_preamble(&mut self, preamble: &SyntaxNode) {
        if self.has_direct_error(preamble) {
            self.emit_verbatim_node(preamble);
            return;
        }
        self.push("---\n");
        let mut emitted_any = false;
        let mut prev_was_standalone_comment = false;
        let mut newlines_since = 0_usize;

        for element in preamble.children_with_tokens() {
            match element {
                NodeOrToken::Token(token) => match token.kind() {
                    SyntaxKind::PreambleFence | SyntaxKind::Whitespace => {}
                    SyntaxKind::Newline => newlines_since += 1,
                    SyntaxKind::LineComment => {
                        if emitted_any && newlines_since == 0 {
                            self.push(" ");
                            self.push(token.text());
                            prev_was_standalone_comment = false;
                        } else {
                            if emitted_any {
                                self.ensure_newline();
                                if newlines_since >= 2 {
                                    self.push_newline();
                                }
                            }
                            self.push(token.text());
                            prev_was_standalone_comment = true;
                        }
                        emitted_any = true;
                        newlines_since = 0;
                    }
                    _ => {}
                },
                NodeOrToken::Node(node) => {
                    if emitted_any {
                        self.ensure_newline();
                        if newlines_since >= 2
                            || (!prev_was_standalone_comment
                                && Self::is_block_declaration(node.kind()))
                        {
                            self.push_newline();
                        }
                    }
                    self.format_declaration(&node, 0);
                    emitted_any = true;
                    prev_was_standalone_comment = false;
                    newlines_since = 0;
                }
            }
        }
        self.ensure_newline();
        self.push("---");
    }

    const fn is_block_declaration(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            SyntaxKind::Metadata
                | SyntaxKind::Settings
                | SyntaxKind::Theme
                | SyntaxKind::Style
                | SyntaxKind::Preset
                | SyntaxKind::Bibliography
                | SyntaxKind::DataStore
                | SyntaxKind::Numbering
                | SyntaxKind::Params
                | SyntaxKind::ComponentDeclaration
        )
    }

    fn format_declaration(&mut self, node: &SyntaxNode, indent: usize) {
        if self.has_error(node) {
            self.emit_verbatim_node(node);
            return;
        }
        match node.kind() {
            SyntaxKind::Import => {
                self.push_indent(indent);
                self.push("import ");
                if let Some(path) = Self::first_token_of_kind(node, SyntaxKind::StringLiteral) {
                    self.push(path.text());
                }
                self.push(" as ");
                if let Some(alias) = node
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .skip_while(|token| token.kind() != SyntaxKind::StringLiteral)
                    .filter(|token| token.kind() == SyntaxKind::Identifier)
                    .nth(1)
                {
                    self.push(alias.text());
                }
            }
            SyntaxKind::Preset => {
                self.push_indent(indent);
                self.push("preset ");
                if let Some(name) = Self::nth_token_of_kind(node, SyntaxKind::Identifier, 1) {
                    self.push(name.text());
                }
                self.push(": ");
                if let Some(kind) =
                    Self::token_after_kind(node, SyntaxKind::Colon, SyntaxKind::Identifier)
                {
                    self.push(kind.text());
                }
                self.push(" ");
                self.format_property_block(node, indent);
            }
            SyntaxKind::Bibliography => {
                self.push_indent(indent);
                self.push("bibliography ");
                if let Some(path) = Self::first_token_of_kind(node, SyntaxKind::StringLiteral) {
                    self.push(path.text());
                } else {
                    self.format_property_block(node, indent);
                }
            }
            SyntaxKind::Metadata => {
                self.push_indent(indent);
                self.push("metadata ");
                self.format_property_block(node, indent);
            }
            SyntaxKind::Settings => {
                self.push_indent(indent);
                self.push("settings ");
                self.format_property_block(node, indent);
            }
            SyntaxKind::Theme => {
                self.push_indent(indent);
                self.push("theme ");
                self.format_property_block(node, indent);
            }
            SyntaxKind::Style => {
                self.push_indent(indent);
                self.push("style ");
                if let Some(qualified) =
                    Self::first_child_of_kind(node, SyntaxKind::QualifiedNameExpression)
                {
                    let segments: Vec<String> = qualified
                        .children_with_tokens()
                        .filter_map(NodeOrToken::into_token)
                        .filter(|token| token.kind() == SyntaxKind::Identifier)
                        .map(|token| token.text().to_owned())
                        .collect();
                    self.push(&segments.join("."));
                } else if let Some(name) = Self::nth_token_of_kind(node, SyntaxKind::Identifier, 1)
                {
                    self.push(name.text());
                }
                self.push(": ");
                if let Some(kind) =
                    Self::token_after_kind(node, SyntaxKind::Colon, SyntaxKind::Identifier)
                {
                    self.push(kind.text());
                }
                self.push(" ");
                self.format_property_block(node, indent);
            }
            SyntaxKind::DataStore => {
                self.push_indent(indent);
                self.push("data_store ");
                if let Some(name) = Self::nth_token_of_kind(node, SyntaxKind::Identifier, 1) {
                    self.push(name.text());
                }
                self.push(" ");
                self.format_property_block(node, indent);
            }
            SyntaxKind::Numbering => {
                self.push_indent(indent);
                self.push("numbering ");
                if let Some(name) = Self::nth_token_of_kind(node, SyntaxKind::Identifier, 1) {
                    self.push(name.text());
                }
                self.push(" ");
                self.format_property_block(node, indent);
            }
            SyntaxKind::Params => self.format_params(node, indent),
            SyntaxKind::EnumDeclaration => self.format_enum_declaration(node, indent),
            SyntaxKind::LetDeclaration => self.format_let_declaration(node, indent),
            SyntaxKind::FunctionDeclaration => self.format_function_declaration(node, indent),
            SyntaxKind::ComponentDeclaration => self.format_component_declaration(node, indent),
            _ => self.emit_verbatim_node(node),
        }
    }

    fn format_property_block(&mut self, node: &SyntaxNode, indent: usize) {
        let inner_indent = indent + INDENT_WIDTH;
        let has_content = node.children_with_tokens().any(|element| match element {
            NodeOrToken::Node(child) => matches!(
                child.kind(),
                SyntaxKind::MetadataProperty
                    | SyntaxKind::SettingsProperty
                    | SyntaxKind::ThemeProperty
                    | SyntaxKind::StyleProperty
                    | SyntaxKind::PresetProperty
                    | SyntaxKind::BibliographyProperty
                    | SyntaxKind::DataStoreProperty
                    | SyntaxKind::NumberingProperty
            ),
            NodeOrToken::Token(token) => token.kind() == SyntaxKind::LineComment,
        });
        if !has_content {
            self.push("{}");
            return;
        }
        self.push("{\n");
        let mut emitted_any = false;
        let mut newlines_since = 0_usize;
        for element in node.children_with_tokens() {
            match element {
                NodeOrToken::Token(token) => match token.kind() {
                    SyntaxKind::Newline => newlines_since += 1,
                    SyntaxKind::LineComment => {
                        if emitted_any && newlines_since == 0 {
                            self.push(" ");
                            self.push(token.text());
                        } else {
                            if emitted_any {
                                self.ensure_newline();
                                if newlines_since >= 2 {
                                    self.push_newline();
                                }
                            }
                            self.push_indent(inner_indent);
                            self.push(token.text());
                        }
                        emitted_any = true;
                        newlines_since = 0;
                    }
                    _ => {}
                },
                NodeOrToken::Node(child)
                    if matches!(
                        child.kind(),
                        SyntaxKind::MetadataProperty
                            | SyntaxKind::SettingsProperty
                            | SyntaxKind::ThemeProperty
                            | SyntaxKind::StyleProperty
                            | SyntaxKind::PresetProperty
                            | SyntaxKind::BibliographyProperty
                            | SyntaxKind::DataStoreProperty
                            | SyntaxKind::NumberingProperty
                    ) =>
                {
                    if emitted_any {
                        self.ensure_newline();
                        if newlines_since >= 2 {
                            self.push_newline();
                        }
                    }
                    self.push_indent(inner_indent);
                    if let Some(name) = Self::first_token_of_kind(&child, SyntaxKind::Identifier) {
                        self.push(name.text());
                    }
                    self.push(": ");
                    if let Some(value) = Self::first_child_of_kind(&child, SyntaxKind::Expression) {
                        self.format_expression(&value, inner_indent);
                    }
                    emitted_any = true;
                    newlines_since = 0;
                }
                NodeOrToken::Node(_) => {}
            }
        }
        self.ensure_newline();
        self.push_indent(indent);
        self.push("}");
    }

    fn format_params(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        let inner_indent = indent + INDENT_WIDTH;
        let has_content = node.children_with_tokens().any(|element| match element {
            NodeOrToken::Node(child) => child.kind() == SyntaxKind::ParamProperty,
            NodeOrToken::Token(token) => token.kind() == SyntaxKind::LineComment,
        });
        if !has_content {
            self.push("params {}");
            return;
        }
        self.push("params {\n");
        let mut emitted_any = false;
        let mut newlines_since = 0_usize;
        for element in node.children_with_tokens() {
            match element {
                NodeOrToken::Token(token) => match token.kind() {
                    SyntaxKind::Newline => newlines_since += 1,
                    SyntaxKind::LineComment => {
                        if emitted_any && newlines_since == 0 {
                            self.push(" ");
                            self.push(token.text());
                        } else {
                            if emitted_any {
                                self.ensure_newline();
                                if newlines_since >= 2 {
                                    self.push_newline();
                                }
                            }
                            self.push_indent(inner_indent);
                            self.push(token.text());
                        }
                        emitted_any = true;
                        newlines_since = 0;
                    }
                    _ => {}
                },
                NodeOrToken::Node(child) if child.kind() == SyntaxKind::ParamProperty => {
                    if emitted_any {
                        self.ensure_newline();
                        if newlines_since >= 2 {
                            self.push_newline();
                        }
                    }
                    self.push_indent(inner_indent);
                    if let Some(name) = Self::first_token_of_kind(&child, SyntaxKind::Identifier) {
                        self.push(name.text());
                    }
                    self.push(": ");
                    if let Some(ty) = Self::first_child_of_kind(&child, SyntaxKind::TypeExpression)
                    {
                        self.format_type_expression(&ty, inner_indent);
                    }
                    if let Some(default) = Self::first_child_of_kind(&child, SyntaxKind::Expression)
                    {
                        self.push(" = ");
                        self.format_expression(&default, inner_indent);
                    }
                    self.push(",");
                    emitted_any = true;
                    newlines_since = 0;
                }
                NodeOrToken::Node(_) => {}
            }
        }
        self.ensure_newline();
        self.push_indent(indent);
        self.push("}");
    }

    fn format_enum_declaration(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("enum ");
        if let Some(name) = Self::nth_token_of_kind(node, SyntaxKind::Identifier, 1) {
            self.push(name.text());
        }
        let variants: Vec<String> = node
            .children()
            .filter(|child| child.kind() == SyntaxKind::EnumVariant)
            .filter_map(|variant| {
                Self::first_token_of_kind(&variant, SyntaxKind::Identifier)
                    .map(|token| token.text().to_owned())
            })
            .collect();
        if variants.is_empty() && !Self::has_line_comment(node) {
            self.push(" {}");
            return;
        }
        let inline_width = self.current_column()
            + 3
            + variants.iter().map(String::len).sum::<usize>()
            + variants.len().saturating_sub(1) * 2
            + 2;
        if !Self::has_line_comment(node) && inline_width <= MAX_LINE_WIDTH {
            self.push(" { ");
            for (index, variant) in variants.iter().enumerate() {
                if index > 0 {
                    self.push(", ");
                }
                self.push(variant);
            }
            self.push(" }");
            return;
        }
        let inner_indent = indent + INDENT_WIDTH;
        self.push(" {\n");
        let mut emitted_any = false;
        let mut newlines_since = 0_usize;
        for element in node.children_with_tokens() {
            match element {
                NodeOrToken::Token(token) => match token.kind() {
                    SyntaxKind::Newline => newlines_since += 1,
                    SyntaxKind::LineComment => {
                        if emitted_any && newlines_since == 0 {
                            self.push(" ");
                            self.push(token.text());
                        } else {
                            if emitted_any {
                                self.ensure_newline();
                            }
                            self.push_indent(inner_indent);
                            self.push(token.text());
                        }
                        emitted_any = true;
                        newlines_since = 0;
                    }
                    _ => {}
                },
                NodeOrToken::Node(child) if child.kind() == SyntaxKind::EnumVariant => {
                    if emitted_any {
                        self.ensure_newline();
                    }
                    self.push_indent(inner_indent);
                    if let Some(name) = Self::first_token_of_kind(&child, SyntaxKind::Identifier) {
                        self.push(name.text());
                    }
                    self.push(",");
                    emitted_any = true;
                    newlines_since = 0;
                }
                NodeOrToken::Node(_) => {}
            }
        }
        self.ensure_newline();
        self.push_indent(indent);
        self.push("}");
    }

    fn format_let_declaration(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("let ");
        if let Some(name) = Self::nth_token_of_kind(node, SyntaxKind::Identifier, 1) {
            self.push(name.text());
        }
        self.push(" = ");
        if let Some(value) = Self::first_child_of_kind(node, SyntaxKind::Expression) {
            self.format_expression(&value, indent);
        }
    }

    fn format_function_declaration(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("fn ");
        if let Some(name) = Self::nth_token_of_kind(node, SyntaxKind::Identifier, 1) {
            self.push(name.text());
        }
        self.format_callable_parameters(node, indent);
        self.push(" -> ");
        if let Some(ty) = Self::first_child_of_kind(node, SyntaxKind::TypeExpression) {
            self.format_type_expression(&ty, indent);
        }
        self.push(" = ");
        if let Some(body) = Self::first_child_of_kind(node, SyntaxKind::Expression) {
            self.format_expression(&body, indent);
        }
    }

    fn format_component_declaration(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("component ");
        if let Some(name) = Self::nth_token_of_kind(node, SyntaxKind::Identifier, 1) {
            self.push(name.text());
        }
        self.format_callable_parameters(node, indent);
        self.push(" -> ");
        let is_inline = Self::first_token_of_kind(node, SyntaxKind::InlineKeyword).is_some();
        if is_inline {
            self.push("inline [");
            if let Some(seq) = Self::first_child_of_kind(node, SyntaxKind::InlineSequence) {
                self.push(&seq.text().to_string());
            }
            self.push("]");
        } else {
            self.push("blocks ");
            self.format_braced_markup_body(node, indent);
        }
    }

    fn format_callable_parameters(&mut self, node: &SyntaxNode, indent: usize) {
        let params: Vec<SyntaxNode> = node
            .children()
            .filter(|child| child.kind() == SyntaxKind::CallableParameter)
            .collect();
        self.push("(");
        let rendered: Vec<String> = params
            .iter()
            .map(|param| self.format_to_string(|w| w.format_callable_parameter(param, indent)))
            .collect();
        let single_line_len = self.current_column()
            + rendered.iter().map(String::len).sum::<usize>()
            + rendered.len().saturating_sub(1) * 2
            + 1;
        if rendered.iter().all(|s| !s.contains('\n')) && single_line_len <= MAX_LINE_WIDTH {
            for (index, item) in rendered.iter().enumerate() {
                if index > 0 {
                    self.push(", ");
                }
                self.push(item);
            }
            self.push(")");
        } else {
            let inner_indent = indent + INDENT_WIDTH;
            self.push("\n");
            for param in &params {
                self.push_indent(inner_indent);
                self.format_callable_parameter(param, inner_indent);
                self.push(",\n");
            }
            self.push_indent(indent);
            self.push(")");
        }
    }

    fn format_callable_parameter(&mut self, param: &SyntaxNode, indent: usize) {
        if let Some(name) = Self::first_token_of_kind(param, SyntaxKind::Identifier) {
            self.push(name.text());
        }
        self.push(": ");
        if let Some(ty) = Self::first_child_of_kind(param, SyntaxKind::TypeExpression) {
            self.format_type_expression(&ty, indent);
        }
        if let Some(default) = Self::first_child_of_kind(param, SyntaxKind::Expression) {
            self.push(" = ");
            self.format_expression(&default, indent);
        }
    }

    pub(super) fn format_type_expression(&mut self, node: &SyntaxNode, indent: usize) {
        if Self::first_token_of_kind(node, SyntaxKind::LeftBrace).is_some() {
            let fields: Vec<SyntaxNode> = node
                .children()
                .filter(|child| child.kind() == SyntaxKind::TypeField)
                .collect();
            if fields.is_empty() {
                self.push("{}");
                return;
            }
            let rendered: Vec<String> = fields
                .iter()
                .map(|field| self.format_to_string(|w| w.format_type_field(field, indent)))
                .collect();
            let inline_len = self.current_column()
                + 4
                + rendered.iter().map(String::len).sum::<usize>()
                + rendered.len().saturating_sub(1) * 2;
            if rendered.iter().all(|s| !s.contains('\n'))
                && !Self::has_line_comment(node)
                && inline_len <= MAX_LINE_WIDTH
            {
                self.push("{ ");
                for (index, item) in rendered.iter().enumerate() {
                    if index > 0 {
                        self.push(", ");
                    }
                    self.push(item);
                }
                self.push(" }");
            } else {
                let inner_indent = indent + INDENT_WIDTH;
                self.push("{\n");
                for field in &fields {
                    self.push_indent(inner_indent);
                    self.format_type_field(field, inner_indent);
                    self.push(",\n");
                }
                self.push_indent(indent);
                self.push("}");
            }
            return;
        }
        if let Some(qualified) =
            Self::first_child_of_kind(node, SyntaxKind::QualifiedNameExpression)
        {
            self.format_qualified_name(&qualified);
            return;
        }
        if let Some(name) = Self::first_token_of_kind(node, SyntaxKind::Identifier) {
            self.push(name.text());
            if let Some(inner) = Self::first_child_of_kind(node, SyntaxKind::TypeExpression) {
                self.push("<");
                self.format_type_expression(&inner, indent);
                self.push(">");
            }
        }
    }

    fn format_type_field(&mut self, field: &SyntaxNode, indent: usize) {
        if let Some(name) = Self::first_token_of_kind(field, SyntaxKind::Identifier) {
            self.push(name.text());
        }
        self.push(": ");
        if let Some(ty) = Self::first_child_of_kind(field, SyntaxKind::TypeExpression) {
            self.format_type_expression(&ty, indent);
        }
    }
}
