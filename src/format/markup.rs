use rowan::NodeOrToken;

use crate::syntax::{SyntaxKind, SyntaxNode};

use super::{FormatWriter, INDENT_WIDTH};

impl FormatWriter {
    pub(super) fn format_document(&mut self, doc: &SyntaxNode) {
        if self.has_direct_error(doc) {
            self.emit_verbatim_node(doc);
            return;
        }
        let is_explicit = Self::first_token_of_kind(doc, SyntaxKind::At).is_some();
        if is_explicit {
            self.push("@document ");
            self.format_braced_markup_body(doc, 0);
        } else {
            self.format_markup_children(doc, 0);
        }
    }

    pub(super) fn format_braced_markup_body(&mut self, container: &SyntaxNode, indent: usize) {
        let inner_indent = indent + INDENT_WIDTH;
        let has_content = Self::has_braced_content(container);
        if !has_content {
            self.push("{}");
            return;
        }
        self.push("{\n");
        self.format_markup_children(container, inner_indent);
        self.ensure_newline();
        self.push_indent(indent);
        self.push("}");
    }

    fn has_braced_content(container: &SyntaxNode) -> bool {
        let mut inside_braces = false;
        for element in container.children_with_tokens() {
            match element {
                NodeOrToken::Token(token) => match token.kind() {
                    SyntaxKind::LeftBrace => inside_braces = true,
                    SyntaxKind::RightBrace => break,
                    SyntaxKind::LineComment if inside_braces => return true,
                    _ => {}
                },
                NodeOrToken::Node(child) if inside_braces => {
                    if !matches!(child.kind(), SyntaxKind::ArgumentList) {
                        return true;
                    }
                }
                NodeOrToken::Node(_) => {}
            }
        }
        false
    }

    fn format_markup_children(&mut self, container: &SyntaxNode, indent: usize) {
        let has_braces = Self::first_token_of_kind(container, SyntaxKind::LeftBrace).is_some();
        let mut inside = !has_braces;
        let mut emitted_any = false;
        let mut prev_ended_with_newline = false;
        let mut newlines_since = 0_usize;

        for element in container.children_with_tokens() {
            match element {
                NodeOrToken::Token(token) => match token.kind() {
                    SyntaxKind::LeftBrace if !inside => {
                        inside = true;
                        newlines_since = 0;
                    }
                    SyntaxKind::RightBrace if inside => break,
                    SyntaxKind::Newline if inside => newlines_since += 1,
                    SyntaxKind::LineComment if inside => {
                        if emitted_any
                            && !prev_ended_with_newline
                            && newlines_since == 0
                            && !self.output.ends_with('\n')
                        {
                            self.push(" ");
                            self.push(token.text());
                        } else {
                            if emitted_any {
                                self.ensure_newline();
                                if newlines_since + usize::from(prev_ended_with_newline) >= 2 {
                                    self.push_newline();
                                }
                            }
                            self.push_indent(indent);
                            self.push(token.text());
                        }
                        emitted_any = true;
                        prev_ended_with_newline = false;
                        newlines_since = 0;
                    }
                    _ => {}
                },
                NodeOrToken::Node(node) if inside => {
                    if emitted_any {
                        self.ensure_newline();
                        if newlines_since + usize::from(prev_ended_with_newline) >= 2 {
                            self.push_newline();
                        }
                    }
                    self.format_markup_node(&node, indent);
                    emitted_any = true;
                    prev_ended_with_newline = Self::node_ends_with_newline(&node);
                    newlines_since = 0;
                }
                NodeOrToken::Node(_) => {}
            }
        }
    }

    fn format_markup_node(&mut self, node: &SyntaxNode, indent: usize) {
        if self.has_error(node) {
            self.emit_verbatim_node(node);
            return;
        }
        match node.kind() {
            SyntaxKind::Section => self.format_section(node, indent),
            SyntaxKind::Header => self.format_header_footer(node, "@header", indent),
            SyntaxKind::Footer => self.format_header_footer(node, "@footer", indent),
            SyntaxKind::Paragraph => self.format_paragraph(node, indent),
            SyntaxKind::ProseScope => self.format_prose_scope(node, indent),
            SyntaxKind::ProseParagraph => self.format_prose_paragraph(node, indent),
            SyntaxKind::Heading => self.format_heading(node, indent),
            SyntaxKind::List => self.format_list(node, indent, 0),
            SyntaxKind::ListItem => self.format_explicit_list_item(node, indent),
            SyntaxKind::Table => self.format_table(node, indent),
            SyntaxKind::TableHeader => self.format_table_row_node(node, "@thead", indent),
            SyntaxKind::TableRow => self.format_table_row_node(node, "@row", indent),
            SyntaxKind::TableCell => self.format_table_cell(node, indent),
            SyntaxKind::Image => self.format_image(node, indent),
            SyntaxKind::Textbox => self.format_textbox(node, indent),
            SyntaxKind::MathBlock => self.format_math_block(node, indent),
            SyntaxKind::CodeBlock => self.format_code_block(node, indent),
            SyntaxKind::Toc => self.format_toc(node, indent),
            SyntaxKind::Caption => self.format_caption(node, indent),
            SyntaxKind::BibliographyBlock => self.format_bibliography_block(node, indent),
            SyntaxKind::BreakBlock => self.format_break_block(node, indent),
            SyntaxKind::ContentControl => self.format_block_content_control(node, indent),
            SyntaxKind::IfBlock => self.format_if_block(node, indent),
            SyntaxKind::ForBlock => self.format_for_block(node, indent),
            SyntaxKind::MatchBlock => self.format_match_block(node, indent),
            SyntaxKind::BlockCall => self.format_block_call(node, indent),
            SyntaxKind::IncludeDirective => self.format_include_directive(node, indent),
            SyntaxKind::ChildrenDirective => {
                self.push_indent(indent);
                self.push("@children");
            }
            _ => self.emit_verbatim_node(node),
        }
    }

    fn format_section(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@section");
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
        self.push(" ");
        self.format_braced_markup_body(node, indent);
    }

    fn format_header_footer(&mut self, node: &SyntaxNode, directive: &str, indent: usize) {
        self.push_indent(indent);
        self.push(directive);
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
        self.push(" ");
        self.format_braced_markup_body(node, indent);
    }

    fn format_paragraph(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@p");
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
        self.push("[");
        if let Some(seq) = Self::first_child_of_kind(node, SyntaxKind::InlineSequence) {
            self.push(&seq.text().to_string());
        }
        self.push("]");
    }

    fn format_prose_paragraph(&mut self, node: &SyntaxNode, indent: usize) {
        let mut emitted_any = false;
        for element in node.children_with_tokens() {
            match element {
                NodeOrToken::Node(line)
                    if matches!(
                        line.kind(),
                        SyntaxKind::ProseLine | SyntaxKind::EscapedProseLine
                    ) =>
                {
                    if emitted_any {
                        self.ensure_newline();
                    }
                    self.push_indent(indent);
                    if line.kind() == SyntaxKind::EscapedProseLine {
                        self.push("\\");
                    }
                    if let Some(seq) = Self::first_child_of_kind(&line, SyntaxKind::InlineSequence)
                    {
                        self.push(&seq.text().to_string());
                    }
                    emitted_any = true;
                }
                NodeOrToken::Token(token) if token.kind() == SyntaxKind::LineComment => {
                    if emitted_any {
                        self.ensure_newline();
                    }
                    self.push_indent(indent);
                    self.push(token.text());
                    emitted_any = true;
                }
                _ => {}
            }
        }
    }

    fn format_heading(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        if let Some(marker) = Self::first_token_of_kind(node, SyntaxKind::HeadingMarker) {
            self.push(marker.text());
            self.push(" ");
            if let Some(seq) = Self::first_child_of_kind(node, SyntaxKind::InlineSequence) {
                self.push(&seq.text().to_string());
            }
        } else {
            self.push("@heading");
            if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
                self.format_argument_list(&args, indent);
            }
            self.push("[");
            if let Some(seq) = Self::first_child_of_kind(node, SyntaxKind::InlineSequence) {
                self.push(&seq.text().to_string());
            }
            self.push("]");
        }
    }

    fn format_list(&mut self, node: &SyntaxNode, indent: usize, markdown_depth: usize) {
        let is_explicit = Self::first_token_of_kind(node, SyntaxKind::At).is_some();
        if is_explicit {
            self.push_indent(indent);
            self.push("@list");
            if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
                self.format_argument_list(&args, indent);
            }
            self.push(" ");
            self.format_braced_markup_body(node, indent);
        } else {
            let mut emitted_any = false;
            for child in node.children() {
                match child.kind() {
                    SyntaxKind::ListItem => {
                        if emitted_any {
                            self.ensure_newline();
                        }
                        self.format_markdown_list_item(
                            &child,
                            indent + markdown_depth * INDENT_WIDTH,
                        );
                        emitted_any = true;
                    }
                    SyntaxKind::List => {
                        if emitted_any {
                            self.ensure_newline();
                        }
                        self.format_list(&child, indent, markdown_depth + 1);
                        emitted_any = true;
                    }
                    _ => {}
                }
            }
        }
    }

    fn format_markdown_list_item(&mut self, item: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        if let Some(ordered) = Self::first_child_of_kind(item, SyntaxKind::OrderedListMarker) {
            if let Some(number) = Self::first_token_of_kind(&ordered, SyntaxKind::IntegerLiteral) {
                self.push(number.text());
            }
            self.push(". ");
        } else {
            self.push("- ");
        }
        if let Some(seq) = Self::first_child_of_kind(item, SyntaxKind::InlineSequence) {
            self.push(&seq.text().to_string());
        }
    }

    fn format_explicit_list_item(&mut self, item: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@item");
        if Self::first_token_of_kind(item, SyntaxKind::LeftBrace).is_some() {
            self.push(" ");
            self.format_braced_markup_body(item, indent);
        } else {
            self.push("[");
            if let Some(seq) = Self::first_child_of_kind(item, SyntaxKind::InlineSequence) {
                self.push(&seq.text().to_string());
            }
            self.push("]");
        }
    }

    fn format_table(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@table");
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
        self.push(" ");
        self.format_braced_markup_body(node, indent);
    }

    fn format_table_row_node(&mut self, node: &SyntaxNode, directive: &str, indent: usize) {
        self.push_indent(indent);
        self.push(directive);
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
        self.push(" ");
        self.format_braced_markup_body(node, indent);
    }

    fn format_table_cell(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@cell");
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
        if Self::first_token_of_kind(node, SyntaxKind::LeftBrace).is_some() {
            self.push(" ");
            self.format_braced_markup_body(node, indent);
        } else {
            self.push("[");
            if let Some(seq) = Self::first_child_of_kind(node, SyntaxKind::InlineSequence) {
                self.push(&seq.text().to_string());
            }
            self.push("]");
        }
    }

    fn format_image(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@image");
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
    }

    fn format_prose_scope(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@prose");
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
        self.push(" ");
        self.format_braced_markup_body(node, indent);
    }

    fn format_textbox(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@textbox");
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
        self.push(" ");
        self.format_braced_markup_body(node, indent);
    }

    fn format_math_block(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        if Self::first_token_of_kind(node, SyntaxKind::DoubleDollar).is_some() {
            self.push("$$");
            if let Some(content) = Self::first_token_of_kind(node, SyntaxKind::MathContent) {
                self.push(content.text());
            }
            self.push("$$");
            return;
        }
        self.push("@math");
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
        if Self::first_token_of_kind(node, SyntaxKind::LeftBrace).is_some() {
            self.push(" {");
            if let Some(content) = Self::first_token_of_kind(node, SyntaxKind::MathContent) {
                self.push(content.text());
            }
            self.push("}");
        }
    }

    fn format_code_block(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@code");
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
        if Self::first_token_of_kind(node, SyntaxKind::LeftBrace).is_some() {
            self.push(" {");
            if let Some(content) = Self::first_token_of_kind(node, SyntaxKind::CodeContent) {
                self.push(content.text());
            }
            self.push("}");
        }
    }

    fn format_toc(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@word.");
        let name = Self::nth_token_of_kind(node, SyntaxKind::Identifier, 1);
        self.push(name.as_ref().map_or("toc", |token| token.text()));
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
    }

    fn format_caption(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@caption");
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
        self.push("[");
        if let Some(seq) = Self::first_child_of_kind(node, SyntaxKind::InlineSequence) {
            self.push(&seq.text().to_string());
        }
        self.push("]");
    }

    fn format_bibliography_block(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@bibliography");
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
    }

    fn format_break_block(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@");
        if let Some(name) = Self::first_token_of_kind(node, SyntaxKind::Identifier) {
            self.push(name.text());
        }
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            let has_args = args.children().any(|child| {
                matches!(
                    child.kind(),
                    SyntaxKind::PositionalArgument | SyntaxKind::NamedArgument
                )
            });
            if has_args || Self::has_line_comment(&args) {
                self.format_argument_list(&args, indent);
            }
        }
    }

    fn format_block_content_control(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@sdt.");
        if let Some(kind) = Self::nth_token_of_kind(node, SyntaxKind::Identifier, 1) {
            self.push(kind.text());
        }
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        }
        self.push(" ");
        self.format_braced_markup_body(node, indent);
    }

    fn format_if_block(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@if ");
        if let Some(cond) = Self::first_child_of_kind(node, SyntaxKind::Expression) {
            self.format_expression(&cond, indent);
        }
        self.push(" ");
        if let Some(branch) = Self::first_child_of_kind(node, SyntaxKind::IfBranch) {
            self.format_braced_markup_body(&branch, indent);
        }
        if let Some(else_branch) = Self::first_child_of_kind(node, SyntaxKind::ElseBranch) {
            self.push(" @else ");
            self.format_braced_markup_body(&else_branch, indent);
        }
    }

    fn format_for_block(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@for ");
        if let Some(binding) = Self::first_token_of_kind(node, SyntaxKind::Identifier) {
            self.push(binding.text());
        }
        self.push(" in ");
        if let Some(iterable) = Self::first_child_of_kind(node, SyntaxKind::Expression) {
            self.format_expression(&iterable, indent);
        }
        self.push(" ");
        if let Some(body) = Self::first_child_of_kind(node, SyntaxKind::ForBody) {
            self.format_braced_markup_body(&body, indent);
        }
    }

    fn format_match_block(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@match ");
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
                    self.format_braced_markup_body(&arm, inner_indent);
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

    fn format_include_directive(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@include");
        if let Some(args) = Self::first_child_of_kind(node, SyntaxKind::ArgumentList) {
            self.format_argument_list(&args, indent);
        } else if let Some(path) = Self::first_token_of_kind(node, SyntaxKind::StringLiteral) {
            self.push(" ");
            self.push(path.text());
        }
    }

    fn format_block_call(&mut self, node: &SyntaxNode, indent: usize) {
        self.push_indent(indent);
        self.push("@");
        if let Some(call) = Self::first_child_of_kind(node, SyntaxKind::CallExpression) {
            self.format_call_expression(&call, indent);
        }
        if let Some(body) = Self::first_child_of_kind(node, SyntaxKind::BlockCallBody) {
            self.push(" ");
            self.format_braced_markup_body(&body, indent);
        }
    }
}
