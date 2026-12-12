use rowan::NodeOrToken;

use crate::syntax::{SyntaxKind, SyntaxNode};

use super::{FormatWriter, INDENT_WIDTH, MAX_LINE_WIDTH};

impl FormatWriter {
    pub(super) fn format_argument_list(&mut self, node: &SyntaxNode, indent: usize) {
        if self.has_error(node) {
            self.emit_verbatim_node(node);
            return;
        }
        let args: Vec<SyntaxNode> = node
            .children()
            .filter(|child| {
                matches!(
                    child.kind(),
                    SyntaxKind::PositionalArgument | SyntaxKind::NamedArgument
                )
            })
            .collect();
        if args.is_empty() && !Self::has_line_comment(node) {
            self.push("()");
            return;
        }
        let rendered: Vec<String> = args
            .iter()
            .map(|arg| self.format_to_string(|w| w.format_argument(arg, indent)))
            .collect();
        let single_line_len = self.current_column()
            + 2
            + rendered.iter().map(String::len).sum::<usize>()
            + rendered.len().saturating_sub(1) * 2;
        let can_inline = !Self::has_line_comment(node)
            && rendered.iter().all(|s| !s.contains('\n'))
            && single_line_len <= MAX_LINE_WIDTH;
        if can_inline {
            self.push("(");
            for (index, item) in rendered.iter().enumerate() {
                if index > 0 {
                    self.push(", ");
                }
                self.push(item);
            }
            self.push(")");
            return;
        }

        let inner_indent = indent + INDENT_WIDTH;
        self.push("(\n");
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
                NodeOrToken::Node(child)
                    if matches!(
                        child.kind(),
                        SyntaxKind::PositionalArgument | SyntaxKind::NamedArgument
                    ) =>
                {
                    if emitted_any {
                        self.ensure_newline();
                    }
                    self.push_indent(inner_indent);
                    self.format_argument(&child, inner_indent);
                    self.push(",");
                    emitted_any = true;
                    newlines_since = 0;
                }
                NodeOrToken::Node(_) => {}
            }
        }
        self.ensure_newline();
        self.push_indent(indent);
        self.push(")");
    }

    fn format_argument(&mut self, arg: &SyntaxNode, indent: usize) {
        match arg.kind() {
            SyntaxKind::PositionalArgument => {
                if let Some(expr) = Self::first_child_of_kind(arg, SyntaxKind::Expression) {
                    self.format_expression(&expr, indent);
                }
            }
            SyntaxKind::NamedArgument => {
                if let Some(name) = Self::first_token_of_kind(arg, SyntaxKind::Identifier) {
                    self.push(name.text());
                }
                self.push(": ");
                if let Some(expr) = Self::first_child_of_kind(arg, SyntaxKind::Expression) {
                    self.format_expression(&expr, indent);
                }
            }
            _ => self.emit_verbatim_node(arg),
        }
    }

    pub(super) fn format_expression(&mut self, expr: &SyntaxNode, indent: usize) {
        if self.has_error(expr) {
            self.emit_verbatim_node(expr);
            return;
        }
        for element in expr.children_with_tokens() {
            match element {
                NodeOrToken::Token(token) => match token.kind() {
                    SyntaxKind::Whitespace | SyntaxKind::Newline => {}
                    SyntaxKind::LineComment => {
                        self.push(" ");
                        self.push(token.text());
                        self.push("\n");
                        self.push_indent(indent);
                    }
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
                    | SyntaxKind::Coalesce => {
                        self.push(" ");
                        self.push(token.text());
                        self.push(" ");
                    }
                    SyntaxKind::Minus
                    | SyntaxKind::Bang
                    | SyntaxKind::LeftParen
                    | SyntaxKind::RightParen
                    | SyntaxKind::StringLiteral
                    | SyntaxKind::ColorLiteral
                    | SyntaxKind::LengthLiteral
                    | SyntaxKind::IntegerLiteral
                    | SyntaxKind::DecimalLiteral
                    | SyntaxKind::Identifier
                    | SyntaxKind::NoneKeyword => {
                        self.push(token.text());
                    }
                    _ => self.push(token.text()),
                },
                NodeOrToken::Node(child) => match child.kind() {
                    SyntaxKind::Expression => self.format_expression(&child, indent),
                    SyntaxKind::ListExpression => self.format_list_expression(&child, indent),
                    SyntaxKind::RecordExpression => self.format_record_expression(&child, indent),
                    SyntaxKind::QualifiedNameExpression => self.format_qualified_name(&child),
                    SyntaxKind::DotVariantExpression => self.format_dot_variant(&child),
                    SyntaxKind::IntegerRangeExpression => self.format_integer_range(&child),
                    SyntaxKind::CallExpression => self.format_call_expression(&child, indent),
                    SyntaxKind::IfExpression => self.format_if_expression(&child, indent),
                    SyntaxKind::MatchExpression => self.format_match_expression(&child, indent),
                    _ => self.emit_verbatim_node(&child),
                },
            }
        }
    }

    fn format_list_expression(&mut self, node: &SyntaxNode, indent: usize) {
        if let Some(comp) = Self::first_child_of_kind(node, SyntaxKind::ListComprehensionExpression)
        {
            self.push("[");
            self.format_list_comprehension(&comp, indent);
            self.push("]");
            return;
        }
        let items: Vec<SyntaxNode> = node
            .children()
            .filter(|child| child.kind() == SyntaxKind::Expression)
            .collect();
        if items.is_empty() && !Self::has_line_comment(node) {
            self.push("[]");
            return;
        }
        let rendered: Vec<String> = items
            .iter()
            .map(|item| self.format_to_string(|w| w.format_expression(item, indent)))
            .collect();
        let single_line_len = self.current_column()
            + 2
            + rendered.iter().map(String::len).sum::<usize>()
            + rendered.len().saturating_sub(1) * 2;
        let has_record_item = items.iter().any(|item| {
            item.children()
                .any(|child| child.kind() == SyntaxKind::RecordExpression)
        });
        let can_inline = !Self::has_line_comment(node)
            && !(has_record_item && items.len() > 1)
            && rendered.iter().all(|s| !s.contains('\n'))
            && single_line_len <= MAX_LINE_WIDTH;
        if can_inline {
            self.push("[");
            for (index, item) in rendered.iter().enumerate() {
                if index > 0 {
                    self.push(", ");
                }
                self.push(item);
            }
            self.push("]");
            return;
        }

        let inner_indent = indent + INDENT_WIDTH;
        self.push("[\n");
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
                NodeOrToken::Node(child) if child.kind() == SyntaxKind::Expression => {
                    if emitted_any {
                        self.ensure_newline();
                    }
                    self.push_indent(inner_indent);
                    self.format_expression(&child, inner_indent);
                    self.push(",");
                    emitted_any = true;
                    newlines_since = 0;
                }
                NodeOrToken::Node(_) => {}
            }
        }
        self.ensure_newline();
        self.push_indent(indent);
        self.push("]");
    }

    fn format_list_comprehension(&mut self, node: &SyntaxNode, indent: usize) {
        let exprs: Vec<SyntaxNode> = node
            .children()
            .filter(|child| child.kind() == SyntaxKind::Expression)
            .collect();
        if let Some(element) = exprs.first() {
            self.format_expression(element, indent);
        }
        self.push(" for ");
        if let Some(binding) = Self::first_token_of_kind(node, SyntaxKind::Identifier) {
            self.push(binding.text());
        }
        self.push(" in ");
        if let Some(iterable) = exprs.get(1) {
            self.format_expression(iterable, indent);
        }
        if let Some(filter) = exprs.get(2) {
            self.push(" if ");
            self.format_expression(filter, indent);
        }
    }

    fn format_record_expression(&mut self, node: &SyntaxNode, indent: usize) {
        let fields: Vec<SyntaxNode> = node
            .children()
            .filter(|child| child.kind() == SyntaxKind::NamedArgument)
            .collect();
        if fields.is_empty() && !Self::has_line_comment(node) {
            self.push("{}");
            return;
        }
        let rendered: Vec<String> = fields
            .iter()
            .map(|field| self.format_to_string(|w| w.format_argument(field, indent)))
            .collect();
        let single_line_len = self.current_column()
            + 4
            + rendered.iter().map(String::len).sum::<usize>()
            + rendered.len().saturating_sub(1) * 2;
        let can_inline = !Self::has_line_comment(node)
            && fields.len() <= 4
            && rendered.iter().all(|s| !s.contains('\n'))
            && single_line_len <= MAX_LINE_WIDTH;
        if can_inline {
            self.push("{ ");
            for (index, item) in rendered.iter().enumerate() {
                if index > 0 {
                    self.push(", ");
                }
                self.push(item);
            }
            self.push(" }");
            return;
        }

        let inner_indent = indent + INDENT_WIDTH;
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
                            }
                            self.push_indent(inner_indent);
                            self.push(token.text());
                        }
                        emitted_any = true;
                        newlines_since = 0;
                    }
                    _ => {}
                },
                NodeOrToken::Node(child) if child.kind() == SyntaxKind::NamedArgument => {
                    if emitted_any {
                        self.ensure_newline();
                    }
                    self.push_indent(inner_indent);
                    self.format_argument(&child, inner_indent);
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

    pub(super) fn format_qualified_name(&mut self, node: &SyntaxNode) {
        for element in node.children_with_tokens() {
            if let NodeOrToken::Token(token) = element
                && matches!(
                    token.kind(),
                    SyntaxKind::Identifier | SyntaxKind::Dot | SyntaxKind::OptionalDot
                )
            {
                self.push(token.text());
            }
        }
    }

    fn format_dot_variant(&mut self, node: &SyntaxNode) {
        for element in node.children_with_tokens() {
            if let NodeOrToken::Token(token) = element
                && !matches!(
                    token.kind(),
                    SyntaxKind::Whitespace | SyntaxKind::Newline | SyntaxKind::LineComment
                )
            {
                self.push(token.text());
            }
        }
    }

    fn format_integer_range(&mut self, node: &SyntaxNode) {
        for element in node.children_with_tokens() {
            if let NodeOrToken::Token(token) = element
                && matches!(
                    token.kind(),
                    SyntaxKind::IntegerLiteral | SyntaxKind::RangeInclusive
                )
            {
                self.push(token.text());
            }
        }
    }

    pub(super) fn format_call_expression(&mut self, node: &SyntaxNode, indent: usize) {
        if let Some(qualified) =
            Self::first_child_of_kind(node, SyntaxKind::QualifiedNameExpression)
        {
            self.format_qualified_name(&qualified);
        } else if let Some(callee) = Self::first_token_of_kind(node, SyntaxKind::Identifier) {
            self.push(callee.text());
        }
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
    }

    fn format_if_expression(&mut self, node: &SyntaxNode, indent: usize) {
        let exprs: Vec<SyntaxNode> = node
            .children()
            .filter(|child| child.kind() == SyntaxKind::Expression)
            .collect();
        self.push("if ");
        if let Some(cond) = exprs.first() {
            self.format_expression(cond, indent);
        }
        self.push(" { ");
        if let Some(then_expr) = exprs.get(1) {
            self.format_expression(then_expr, indent);
        }
        self.push(" } else ");
        if let Some(else_expr) = exprs.get(2) {
            let is_else_if = else_expr
                .children()
                .any(|child| child.kind() == SyntaxKind::IfExpression);
            if is_else_if {
                self.format_expression(else_expr, indent);
            } else {
                self.push("{ ");
                self.format_expression(else_expr, indent);
                self.push(" }");
            }
        }
    }

    fn format_match_expression(&mut self, node: &SyntaxNode, indent: usize) {
        self.push("match ");
        if let Some(scrutinee) = Self::first_child_of_kind(node, SyntaxKind::Expression) {
            self.format_expression(&scrutinee, indent);
        }
        let inner_indent = indent + INDENT_WIDTH;
        self.push(" {\n");
        let mut inside = false;
        let mut emitted_any = false;
        let mut newlines_since = 0_usize;
        for element in node.children_with_tokens() {
            match element {
                NodeOrToken::Token(token) => match token.kind() {
                    SyntaxKind::LeftBrace if !inside => {
                        inside = true;
                        newlines_since = 0;
                    }
                    SyntaxKind::RightBrace if inside => break,
                    SyntaxKind::Newline if inside => newlines_since += 1,
                    SyntaxKind::LineComment if inside => {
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
                NodeOrToken::Node(arm) if inside && arm.kind() == SyntaxKind::MatchArm => {
                    if emitted_any {
                        self.ensure_newline();
                    }
                    self.push_indent(inner_indent);
                    if let Some(pattern) = Self::first_child_of_kind(&arm, SyntaxKind::MatchPattern)
                    {
                        self.format_match_pattern(&pattern);
                    }
                    self.push(" => ");
                    if let Some(value) = Self::first_child_of_kind(&arm, SyntaxKind::Expression) {
                        self.format_expression(&value, inner_indent);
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

    pub(super) fn format_match_pattern(&mut self, pattern: &SyntaxNode) {
        for element in pattern.children_with_tokens() {
            if let NodeOrToken::Token(token) = element
                && !matches!(
                    token.kind(),
                    SyntaxKind::Whitespace | SyntaxKind::Newline | SyntaxKind::LineComment
                )
            {
                self.push(token.text());
            }
        }
    }
}
