use lsp_types::{Position, Range, SymbolKind};
use rowan::NodeOrToken;

use crate::source::{SourceFile, SourceSpan, Utf16Position};
use crate::syntax::{ComponentKind, Parse, SyntaxKind, SyntaxNode, SyntaxToken};

pub(super) struct SourcePositions;

impl SourcePositions {
    pub(super) fn position(source: &SourceFile, byte_offset: u32) -> Position {
        let clamped = byte_offset.min(source.len());
        let utf16 = source
            .utf16_position(clamped)
            .unwrap_or(Utf16Position::new(0, 0));
        Position::new(utf16.line(), utf16.character())
    }

    pub(super) fn range(source: &SourceFile, span: SourceSpan) -> Range {
        let start = Self::position(source, span.start());
        let end = Self::position(source, span.end().max(span.start()));
        Range::new(start, end)
    }

    pub(super) fn byte_offset(source: &SourceFile, position: Position) -> u32 {
        source.byte_offset_from_utf16(Utf16Position::new(position.line, position.character))
    }

    pub(super) fn full_document_range(source: &SourceFile) -> Range {
        Range::new(Position::new(0, 0), Self::position(source, source.len()))
    }
}

#[derive(Clone, Debug)]
pub(super) struct SymbolEntry {
    pub(super) name: String,
    pub(super) detail: String,
    pub(super) documentation: String,
    pub(super) full_span: SourceSpan,
    pub(super) name_span: SourceSpan,
    pub(super) symbol_kind: SymbolKind,
}

#[derive(Clone, Debug)]
pub(super) struct EnumEntry {
    pub(super) name: String,
    pub(super) full_span: SourceSpan,
    pub(super) name_span: SourceSpan,
    pub(super) variants: Vec<(String, SourceSpan)>,
}

#[derive(Clone, Debug)]
pub(super) struct HeadingEntry {
    pub(super) title: String,
    pub(super) level: u8,
    pub(super) span: SourceSpan,
}

#[derive(Clone, Debug)]
pub(super) struct SectionEntry {
    pub(super) label: String,
    pub(super) span: SourceSpan,
}

#[derive(Clone, Debug, Default)]
pub(super) struct DocumentIndex {
    pub(super) params: Vec<SymbolEntry>,
    pub(super) enums: Vec<EnumEntry>,
    pub(super) lets: Vec<SymbolEntry>,
    pub(super) functions: Vec<SymbolEntry>,
    pub(super) components: Vec<SymbolEntry>,
    pub(super) styles: Vec<SymbolEntry>,
    pub(super) builtin_styles: Vec<SymbolEntry>,
    pub(super) numberings: Vec<SymbolEntry>,
    pub(super) data_stores: Vec<SymbolEntry>,
    pub(super) bookmarks: Vec<SymbolEntry>,
    pub(super) list_ids: Vec<SymbolEntry>,
    pub(super) headings: Vec<HeadingEntry>,
    pub(super) sections: Vec<SectionEntry>,
}

impl DocumentIndex {
    pub(super) fn build(parse: &Parse) -> Self {
        let mut index = Self::default();
        index.collect_preamble(parse);
        index.collect_markup(&parse.syntax());
        index
    }

    pub(super) fn unquote_string(raw: &str) -> Option<String> {
        let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next()? {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    other => out.push(other),
                }
            } else {
                out.push(ch);
            }
        }
        Some(out)
    }

    pub(super) fn find_style(&self, name: &str) -> Option<&SymbolEntry> {
        self.styles.iter().find(|entry| entry.name == name)
    }

    pub(super) fn find_builtin_style(&self, member: &str) -> Option<&SymbolEntry> {
        let qualified = format!("word.styles.{member}");
        self.builtin_styles
            .iter()
            .find(|entry| entry.name == qualified || entry.name == member)
    }

    pub(super) fn find_numbering(&self, name: &str) -> Option<&SymbolEntry> {
        self.numberings.iter().find(|entry| entry.name == name)
    }

    pub(super) fn find_param(&self, name: &str) -> Option<&SymbolEntry> {
        self.params.iter().find(|entry| entry.name == name)
    }

    pub(super) fn find_data_store(&self, name: &str) -> Option<&SymbolEntry> {
        self.data_stores.iter().find(|entry| entry.name == name)
    }

    pub(super) fn find_enum(&self, name: &str) -> Option<&EnumEntry> {
        self.enums.iter().find(|entry| entry.name == name)
    }

    pub(super) fn find_bookmark(&self, name: &str) -> Option<&SymbolEntry> {
        self.bookmarks.iter().find(|entry| entry.name == name)
    }

    pub(super) fn find_list_id(&self, name: &str) -> Option<&SymbolEntry> {
        self.list_ids.iter().find(|entry| entry.name == name)
    }

    pub(super) fn find_value_or_callable(&self, name: &str) -> Option<&SymbolEntry> {
        self.lets
            .iter()
            .chain(self.functions.iter())
            .chain(self.components.iter())
            .chain(self.params.iter())
            .find(|entry| entry.name == name)
    }

    fn collect_preamble(&mut self, parse: &Parse) {
        for params in parse.params() {
            for prop in params.properties() {
                if let Some(name_token) = prop.name() {
                    let name = name_token.text().to_owned();
                    let type_text = prop.param_type().map_or_else(
                        || "unknown".to_owned(),
                        |ty| Self::compact_text(&ty.origin(), parse),
                    );
                    let has_default = prop.default_value().is_some();
                    let detail = if has_default {
                        format!("{type_text} (optional)")
                    } else {
                        type_text.clone()
                    };
                    let documentation = format!("```word-dsl\nparams.{name}: {type_text}\n```");
                    self.params.push(SymbolEntry {
                        name,
                        detail,
                        documentation,
                        full_span: prop.origin(),
                        name_span: SourceSpan::from_range(name_token.text_range()),
                        symbol_kind: SymbolKind::FIELD,
                    });
                }
            }
        }

        for decl in parse.enums() {
            if let Some(name_token) = decl.name() {
                let name = name_token.text().to_owned();
                let variants = decl
                    .variants()
                    .map(|variant| {
                        (
                            variant.text().to_owned(),
                            SourceSpan::from_range(variant.text_range()),
                        )
                    })
                    .collect();
                self.enums.push(EnumEntry {
                    name,
                    full_span: decl.origin(),
                    name_span: SourceSpan::from_range(name_token.text_range()),
                    variants,
                });
            }
        }

        for decl in parse.lets() {
            if let Some(name_token) = decl.name() {
                let name = name_token.text().to_owned();
                let value_preview = decl
                    .value()
                    .map(|expr| Self::compact_text(&expr.origin(), parse))
                    .unwrap_or_default();
                let documentation = format!("```word-dsl\nlet {name} = {value_preview}\n```");
                self.lets.push(SymbolEntry {
                    name,
                    detail: "let binding".to_owned(),
                    documentation,
                    full_span: decl.origin(),
                    name_span: SourceSpan::from_range(name_token.text_range()),
                    symbol_kind: SymbolKind::CONSTANT,
                });
            }
        }

        for decl in parse.functions() {
            if let Some(name_token) = decl.name() {
                let name = name_token.text().to_owned();
                let params: Vec<String> = decl
                    .parameters()
                    .filter_map(|param| {
                        let pname = param.name()?.text().to_owned();
                        let pty = param.param_type().map_or_else(
                            || "_".to_owned(),
                            |ty| Self::compact_text(&ty.origin(), parse),
                        );
                        Some(format!("{pname}: {pty}"))
                    })
                    .collect();
                let ret = decl.return_type().map_or_else(
                    || "_".to_owned(),
                    |ty| Self::compact_text(&ty.origin(), parse),
                );
                let sig = format!("fn {name}({}) -> {ret}", params.join(", "));
                self.functions.push(SymbolEntry {
                    name,
                    detail: sig.clone(),
                    documentation: format!("```word-dsl\n{sig}\n```"),
                    full_span: decl.origin(),
                    name_span: SourceSpan::from_range(name_token.text_range()),
                    symbol_kind: SymbolKind::FUNCTION,
                });
            }
        }

        for decl in parse.components() {
            if let Some(name_token) = decl.name() {
                let name = name_token.text().to_owned();
                let params: Vec<String> = decl
                    .parameters()
                    .filter_map(|param| {
                        let pname = param.name()?.text().to_owned();
                        let pty = param.param_type().map_or_else(
                            || "_".to_owned(),
                            |ty| Self::compact_text(&ty.origin(), parse),
                        );
                        Some(format!("{pname}: {pty}"))
                    })
                    .collect();
                let kind_str = match decl.kind() {
                    Some(ComponentKind::Inline) => "inline",
                    Some(ComponentKind::Blocks) | None => "blocks",
                };
                let sig = format!("component {name}({}) -> {kind_str}", params.join(", "));
                self.components.push(SymbolEntry {
                    name,
                    detail: sig.clone(),
                    documentation: format!("```word-dsl\n{sig}\n```"),
                    full_span: decl.origin(),
                    name_span: SourceSpan::from_range(name_token.text_range()),
                    symbol_kind: SymbolKind::FUNCTION,
                });
            }
        }

        for decl in parse.styles() {
            let kind = decl
                .kind_token()
                .map_or_else(|| "paragraph".to_owned(), |tok| tok.text().to_owned());
            if let Some(name_token) = decl.name() {
                let name = name_token.text().to_owned();
                let detail = format!("{kind} style");
                let documentation = format!("```word-dsl\nstyle {name}: {kind}\n```");
                self.styles.push(SymbolEntry {
                    name,
                    detail,
                    documentation,
                    full_span: decl.origin(),
                    name_span: SourceSpan::from_range(name_token.text_range()),
                    symbol_kind: SymbolKind::STRUCT,
                });
            } else if let Some((name, name_span)) = decl.qualified_name() {
                let detail = format!("built-in {kind} style override");
                let documentation = format!(
                    "```word-dsl\nstyle {name}: {kind}\n```\nCustomizes Word's built-in style."
                );
                self.builtin_styles.push(SymbolEntry {
                    name,
                    detail,
                    documentation,
                    full_span: decl.origin(),
                    name_span,
                    symbol_kind: SymbolKind::STRUCT,
                });
            }
        }

        for decl in parse.numberings() {
            if let Some(name_token) = decl.name() {
                let name = name_token.text().to_owned();
                let mut prop_names = Vec::new();
                for prop in decl.properties() {
                    if let Some(prop_name) = prop.name() {
                        prop_names.push(prop_name.text().to_owned());
                    }
                }
                let detail = if prop_names.iter().any(|p| p == "apply_to_headings") {
                    "numbering (heading outline)".to_owned()
                } else {
                    "numbering definition".to_owned()
                };
                let documentation = format!("```word-dsl\nnumbering {name}\n```");
                self.numberings.push(SymbolEntry {
                    name,
                    detail,
                    documentation,
                    full_span: decl.origin(),
                    name_span: SourceSpan::from_range(name_token.text_range()),
                    symbol_kind: SymbolKind::INTERFACE,
                });
            }
        }

        for decl in parse.data_stores() {
            if let Some(name_token) = decl.name() {
                let name = name_token.text().to_owned();
                let documentation = format!("```word-dsl\ndata_store {name}\n```");
                self.data_stores.push(SymbolEntry {
                    name,
                    detail: "custom XML data store".to_owned(),
                    documentation,
                    full_span: decl.origin(),
                    name_span: SourceSpan::from_range(name_token.text_range()),
                    symbol_kind: SymbolKind::NAMESPACE,
                });
            }
        }
    }

    fn collect_markup(&mut self, root: &SyntaxNode) {
        let mut section_counter = 0_usize;
        for node in root.descendants() {
            match node.kind() {
                SyntaxKind::Bookmark => {
                    if let Some((name, span)) = Self::bookmark_name(&node) {
                        self.bookmarks.push(SymbolEntry {
                            name: name.clone(),
                            detail: "bookmark".to_owned(),
                            documentation: format!("Bookmark `@bookmark(\"{name}\")`"),
                            full_span: SourceSpan::from_range(node.text_range()),
                            name_span: span,
                            symbol_kind: SymbolKind::KEY,
                        });
                    }
                }
                SyntaxKind::List => {
                    if let Some((id, span)) = Self::named_string_arg(&node, "id") {
                        self.list_ids.push(SymbolEntry {
                            name: id.clone(),
                            detail: "list id".to_owned(),
                            documentation: format!("List identifier `id: \"{id}\"` (usable via `continue_from: \"{id}\"`)"),
                            full_span: SourceSpan::from_range(node.text_range()),
                            name_span: span,
                            symbol_kind: SymbolKind::KEY,
                        });
                    }
                }
                SyntaxKind::Heading => {
                    let level = Self::heading_level(&node);
                    let title = node
                        .children()
                        .find(|child| child.kind() == SyntaxKind::InlineSequence)
                        .map_or_else(
                            || format!("Heading {level}"),
                            |seq| seq.text().to_string().trim().to_owned(),
                        );
                    self.headings.push(HeadingEntry {
                        title: if title.is_empty() {
                            format!("Heading {level}")
                        } else {
                            title
                        },
                        level,
                        span: SourceSpan::from_range(node.text_range()),
                    });
                }
                SyntaxKind::Section => {
                    section_counter += 1;
                    self.sections.push(SectionEntry {
                        label: format!("Section {section_counter}"),
                        span: SourceSpan::from_range(node.text_range()),
                    });
                }
                _ => {}
            }
        }
    }

    fn bookmark_name(bookmark: &SyntaxNode) -> Option<(String, SourceSpan)> {
        let args = bookmark
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)?;
        for arg in args.children() {
            let expr = arg
                .children()
                .find(|child| child.kind() == SyntaxKind::Expression)?;
            if arg.kind() == SyntaxKind::PositionalArgument {
                return Self::string_literal_in_expr(&expr);
            }
            if arg.kind() == SyntaxKind::NamedArgument {
                let is_name = Self::first_token(&arg, SyntaxKind::Identifier)
                    .is_some_and(|tok| tok.text() == "name");
                if is_name {
                    return Self::string_literal_in_expr(&expr);
                }
            }
        }
        None
    }

    fn named_string_arg(node: &SyntaxNode, arg_name: &str) -> Option<(String, SourceSpan)> {
        let args = node
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)?;
        for arg in args
            .children()
            .filter(|child| child.kind() == SyntaxKind::NamedArgument)
        {
            let matches_name = Self::first_token(&arg, SyntaxKind::Identifier)
                .is_some_and(|tok| tok.text() == arg_name);
            if matches_name {
                let expr = arg
                    .children()
                    .find(|child| child.kind() == SyntaxKind::Expression)?;
                return Self::string_literal_in_expr(&expr);
            }
        }
        None
    }

    fn string_literal_in_expr(expr: &SyntaxNode) -> Option<(String, SourceSpan)> {
        let token = Self::first_token(expr, SyntaxKind::StringLiteral)?;
        let value = Self::unquote_string(token.text())?;
        Some((value, SourceSpan::from_range(token.text_range())))
    }

    fn heading_level(heading: &SyntaxNode) -> u8 {
        if let Some(marker) = Self::first_token(heading, SyntaxKind::HeadingMarker) {
            return marker.text().len().clamp(1, 9) as u8;
        }
        if let Some(args) = heading
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
        {
            for arg in args.children() {
                if arg.kind() == SyntaxKind::PositionalArgument
                    && let Some(expr) = arg
                        .children()
                        .find(|child| child.kind() == SyntaxKind::Expression)
                    && let Some(tok) = Self::first_token(&expr, SyntaxKind::IntegerLiteral)
                    && let Ok(level) = tok.text().parse::<u8>()
                {
                    return level.clamp(1, 9);
                }
                if arg.kind() == SyntaxKind::NamedArgument
                    && Self::first_token(&arg, SyntaxKind::Identifier)
                        .is_some_and(|tok| tok.text() == "level")
                    && let Some(expr) = arg
                        .children()
                        .find(|child| child.kind() == SyntaxKind::Expression)
                    && let Some(tok) = Self::first_token(&expr, SyntaxKind::IntegerLiteral)
                    && let Ok(level) = tok.text().parse::<u8>()
                {
                    return level.clamp(1, 9);
                }
            }
        }
        1
    }

    fn first_token(node: &SyntaxNode, kind: SyntaxKind) -> Option<SyntaxToken> {
        node.children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|token| token.kind() == kind)
    }

    fn compact_text(span: &SourceSpan, parse: &Parse) -> String {
        let root_text = parse.syntax().text().to_string();
        let start = (span.start() as usize).min(root_text.len());
        let end = (span.end() as usize).clamp(start, root_text.len());
        let slice = &root_text[start..end];
        slice.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}
