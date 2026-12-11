use rowan::{NodeOrToken, TextRange, TextSize};

use crate::syntax::{Parse, SyntaxKind, SyntaxNode, SyntaxToken};

mod expression;
mod markup;
mod preamble;

const INDENT_WIDTH: usize = 2;
const MAX_LINE_WIDTH: usize = 88;

/// Lossless CST formatter for Word DSL source files.
///
/// Formats preamble declarations, expressions, and block markup structure canonically while
/// preserving comments, prose lines, inline bracket sequences, and string/XML literals verbatim.
/// Nodes overlapping syntax errors are left untouched.
#[derive(Clone, Copy, Debug, Default)]
pub struct Formatter;

impl Formatter {
    /// Creates a formatter with canonical Word DSL layout rules (2-space indentation, LF newlines).
    pub const fn new() -> Self {
        Self
    }

    /// Formats `source` and returns the canonical UTF-8 source text.
    ///
    /// Formatting is deterministic and idempotent (`format(format(x)) == format(x)`).
    pub fn format(&self, source: &str) -> String {
        if source.is_empty() {
            return String::new();
        }
        let parse = Parse::new(source);
        let root = parse.syntax();
        let error_ranges = parse
            .diagnostics()
            .iter()
            .map(|diagnostic| {
                let span = diagnostic.primary_span();
                TextRange::new(TextSize::new(span.start()), TextSize::new(span.end()))
            })
            .collect();
        let mut writer = FormatWriter::new(error_ranges);
        writer.format_root(&root);
        writer.finish()
    }

    /// Returns `true` when `source` is already canonically formatted.
    pub fn check(&self, source: &str) -> bool {
        self.format(source) == source
    }
}

pub(super) struct FormatWriter {
    output: String,
    error_ranges: Vec<TextRange>,
}

impl FormatWriter {
    const fn new(error_ranges: Vec<TextRange>) -> Self {
        Self {
            output: String::new(),
            error_ranges,
        }
    }

    fn finish(mut self) -> String {
        if !self.output.is_empty() && !self.output.ends_with('\n') {
            self.output.push('\n');
        }
        self.output
    }

    pub(super) fn push(&mut self, text: &str) {
        self.output.push_str(text);
    }

    pub(super) fn push_indent(&mut self, indent: usize) {
        for _ in 0..indent {
            self.output.push(' ');
        }
    }

    pub(super) fn push_newline(&mut self) {
        self.output.push('\n');
    }

    pub(super) fn ensure_newline(&mut self) {
        if !self.output.is_empty() && !self.output.ends_with('\n') {
            self.output.push('\n');
        }
    }

    pub(super) fn current_column(&self) -> usize {
        self.output
            .rsplit('\n')
            .next()
            .map_or(0, |line| line.chars().count())
    }

    pub(super) fn has_error(&self, node: &SyntaxNode) -> bool {
        let range = node.text_range();
        if self.error_ranges.iter().any(|error| {
            if error.is_empty() {
                range.contains_inclusive(error.start())
            } else {
                range.intersect(*error).is_some()
            }
        }) {
            return true;
        }
        node.descendants_with_tokens()
            .any(|element| element.kind() == SyntaxKind::ErrorToken)
    }

    pub(super) fn has_direct_error(&self, node: &SyntaxNode) -> bool {
        let child_ranges: Vec<TextRange> =
            node.children().map(|child| child.text_range()).collect();
        let has_direct_diagnostic = self.error_ranges.iter().any(|error| {
            let range = node.text_range();
            let inside_node = if error.is_empty() {
                range.contains_inclusive(error.start())
            } else {
                range.intersect(*error).is_some()
            };
            if !inside_node {
                return false;
            }
            !child_ranges.iter().any(|child_range| {
                if error.is_empty() {
                    child_range.contains_inclusive(error.start())
                } else {
                    child_range.intersect(*error).is_some()
                }
            })
        });
        if has_direct_diagnostic {
            return true;
        }
        node.children_with_tokens().any(|element| {
            matches!(
                element,
                NodeOrToken::Token(token) if token.kind() == SyntaxKind::ErrorToken
            )
        })
    }

    pub(super) fn has_line_comment(node: &SyntaxNode) -> bool {
        node.descendants_with_tokens()
            .any(|element| element.kind() == SyntaxKind::LineComment)
    }

    pub(super) fn node_ends_with_newline(node: &SyntaxNode) -> bool {
        node.last_token()
            .is_some_and(|token| token.kind() == SyntaxKind::Newline)
    }

    pub(super) fn format_to_string(&self, render: impl FnOnce(&mut Self)) -> String {
        let mut sub = Self::new(self.error_ranges.clone());
        render(&mut sub);
        sub.output
    }

    pub(super) fn emit_verbatim_node(&mut self, node: &SyntaxNode) {
        let text = node.text().to_string();
        self.output.push_str(&text);
    }

    pub(super) fn first_token_of_kind(node: &SyntaxNode, kind: SyntaxKind) -> Option<SyntaxToken> {
        node.children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|token| token.kind() == kind)
    }

    pub(super) fn nth_token_of_kind(
        node: &SyntaxNode,
        kind: SyntaxKind,
        index: usize,
    ) -> Option<SyntaxToken> {
        node.children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|token| token.kind() == kind)
            .nth(index)
    }

    pub(super) fn token_after_kind(
        node: &SyntaxNode,
        marker: SyntaxKind,
        target: SyntaxKind,
    ) -> Option<SyntaxToken> {
        let mut saw_marker = false;
        for token in node
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
        {
            if saw_marker {
                if token.kind() == target {
                    return Some(token);
                }
            } else if token.kind() == marker {
                saw_marker = true;
            }
        }
        None
    }

    pub(super) fn first_child_of_kind(node: &SyntaxNode, kind: SyntaxKind) -> Option<SyntaxNode> {
        node.children().find(|child| child.kind() == kind)
    }

    pub(super) fn format_root(&mut self, root: &SyntaxNode) {
        // If unrecovered stray tokens sit directly under Root, preserve the file verbatim.
        let has_stray_root_token = root.children_with_tokens().any(|element| {
            matches!(
                element,
                NodeOrToken::Token(token)
                    if !matches!(
                        token.kind(),
                        SyntaxKind::Whitespace | SyntaxKind::Newline | SyntaxKind::LineComment
                    )
            )
        });
        if has_stray_root_token {
            self.emit_verbatim_node(root);
            return;
        }

        let mut emitted_any = false;
        let mut prev_was_preamble = false;
        let mut prev_ended_with_newline = false;
        let mut newlines_since = 0_usize;

        for element in root.children_with_tokens() {
            match element {
                NodeOrToken::Token(token) => match token.kind() {
                    SyntaxKind::Whitespace => {}
                    SyntaxKind::Newline => newlines_since += 1,
                    SyntaxKind::LineComment => {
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
                            self.push(token.text());
                        }
                        emitted_any = true;
                        prev_was_preamble = false;
                        prev_ended_with_newline = false;
                        newlines_since = 0;
                    }
                    _ => self.push(token.text()),
                },
                NodeOrToken::Node(node) => match node.kind() {
                    SyntaxKind::Preamble => {
                        if emitted_any {
                            self.ensure_newline();
                            if newlines_since + usize::from(prev_ended_with_newline) >= 2 {
                                self.push_newline();
                            }
                        }
                        self.format_preamble(&node);
                        emitted_any = true;
                        prev_was_preamble = true;
                        prev_ended_with_newline = false;
                        newlines_since = 0;
                    }
                    SyntaxKind::Document => {
                        let doc_empty = !node.children_with_tokens().any(|child| match child {
                            NodeOrToken::Node(_) => true,
                            NodeOrToken::Token(token) => !matches!(
                                token.kind(),
                                SyntaxKind::Whitespace | SyntaxKind::Newline
                            ),
                        });
                        if doc_empty {
                            continue;
                        }
                        if emitted_any {
                            self.ensure_newline();
                            if prev_was_preamble
                                || newlines_since + usize::from(prev_ended_with_newline) >= 2
                            {
                                self.push_newline();
                            }
                        }
                        self.format_document(&node);
                        emitted_any = true;
                        prev_was_preamble = false;
                        prev_ended_with_newline = Self::node_ends_with_newline(&node);
                        newlines_since = 0;
                    }
                    _ => {
                        self.emit_verbatim_node(&node);
                        emitted_any = true;
                        prev_was_preamble = false;
                        prev_ended_with_newline = Self::node_ends_with_newline(&node);
                        newlines_since = 0;
                    }
                },
            }
        }
    }
}
