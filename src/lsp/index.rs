use std::path::PathBuf;

use indexmap::IndexMap;
use lsp_types::{Position, Range, SymbolKind, Uri};
use rowan::NodeOrToken;

use crate::bib::BibEntry;
use crate::module::ModuleGraph;
use crate::source::{SourceFile, SourceSpan, Utf16Position};
use crate::syntax::{ComponentKind, IncludeDirective, Parse, SyntaxKind, SyntaxNode, SyntaxToken};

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

#[derive(Clone, Debug)]
pub(super) struct ImportEntry {
    pub(super) alias: String,
    pub(super) raw_path: String,
    pub(super) full_span: SourceSpan,
    pub(super) path_span: SourceSpan,
    pub(super) alias_span: SourceSpan,
}

#[derive(Clone, Debug)]
pub(super) struct IncludeEntry {
    pub(super) raw_path: String,
    pub(super) full_span: SourceSpan,
    pub(super) path_span: SourceSpan,
}

#[derive(Clone, Debug)]
pub(super) struct BibSourceEntry {
    pub(super) raw_path: String,
    pub(super) full_span: SourceSpan,
    pub(super) path_span: SourceSpan,
}

#[derive(Clone, Debug)]
pub(super) struct IndexedBibFile {
    pub(super) uri: Uri,
    pub(super) relative_path: String,
    pub(super) entry_count: usize,
}

#[derive(Clone, Debug)]
pub(super) struct IndexedBibEntry {
    pub(super) entry: BibEntry,
    pub(super) uri: Uri,
    pub(super) source: String,
}

#[derive(Clone, Debug)]
pub(super) struct ExternalModule {
    pub(super) uri: Uri,
    pub(super) relative_path: String,
    pub(super) source: String,
    pub(super) index: DocumentIndex,
}

#[derive(Clone, Debug, Default)]
pub(super) struct WorkspaceContext {
    pub(super) imports: IndexMap<String, ExternalModule>,
    pub(super) includes: Vec<ExternalModule>,
    pub(super) inherited_parent: Option<Box<ExternalModule>>,
    pub(super) bib_files: IndexMap<String, IndexedBibFile>,
    pub(super) bib_entries: IndexMap<String, IndexedBibEntry>,
    pub(super) base_dir: Option<PathBuf>,
    pub(super) current_file_name: Option<String>,
}

impl WorkspaceContext {
    pub(super) fn resolve_import(&self, alias: &str) -> Option<&ExternalModule> {
        self.imports.get(alias)
    }

    pub(super) fn resolve_include_by_raw_path(
        &self,
        declaring_rel_path: &str,
        raw_path: &str,
    ) -> Option<&ExternalModule> {
        let normalized = ModuleGraph::resolve_relative_path(declaring_rel_path, raw_path).ok()?;
        self.includes
            .iter()
            .find(|module| module.relative_path == normalized)
            .or_else(|| {
                self.imports
                    .values()
                    .find(|module| module.relative_path == normalized)
            })
    }

    pub(super) fn find_bookmark(&self, name: &str) -> Option<(&ExternalModule, &SymbolEntry)> {
        for module in &self.includes {
            if let Some(entry) = module.index.find_bookmark(name) {
                return Some((module, entry));
            }
        }
        if let Some(parent) = &self.inherited_parent
            && let Some(entry) = parent.index.find_bookmark(name)
        {
            return Some((parent, entry));
        }
        None
    }

    pub(super) fn find_bib_entry(&self, key: &str) -> Option<&IndexedBibEntry> {
        self.bib_entries.get(key)
    }

    pub(super) fn resolve_bib_file_by_raw_path(
        &self,
        declaring_rel_path: &str,
        raw_path: &str,
    ) -> Option<&IndexedBibFile> {
        let normalized = ModuleGraph::resolve_relative_path(declaring_rel_path, raw_path).ok()?;
        self.bib_files.get(&normalized)
    }

    pub(super) fn find_list_id(&self, name: &str) -> Option<(&ExternalModule, &SymbolEntry)> {
        for module in &self.includes {
            if let Some(entry) = module.index.find_list_id(name) {
                return Some((module, entry));
            }
        }
        if let Some(parent) = &self.inherited_parent
            && let Some(entry) = parent.index.find_list_id(name)
        {
            return Some((parent, entry));
        }
        None
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct DocumentIndex {
    pub(super) imports: Vec<ImportEntry>,
    pub(super) includes: Vec<IncludeEntry>,
    pub(super) bib_sources: Vec<BibSourceEntry>,
    pub(super) presets: Vec<SymbolEntry>,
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
        ModuleGraph::unquote_string_literal(raw)
    }

    pub(super) fn find_import(&self, alias: &str) -> Option<&ImportEntry> {
        self.imports.iter().find(|entry| entry.alias == alias)
    }

    pub(super) fn find_preset(&self, name: &str) -> Option<&SymbolEntry> {
        self.presets.iter().find(|entry| entry.name == name)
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

    pub(super) fn find_exported_member(&self, name: &str) -> Option<&SymbolEntry> {
        self.presets
            .iter()
            .chain(self.components.iter())
            .chain(self.functions.iter())
            .chain(self.lets.iter())
            .chain(self.data_stores.iter())
            .find(|entry| entry.name == name)
    }

    fn collect_preamble(&mut self, parse: &Parse) {
        for decl in parse.imports() {
            if let (Some(path_token), Some(alias_token)) = (decl.path_token(), decl.alias_token())
                && let Some(raw_path) = Self::unquote_string(path_token.text())
            {
                self.imports.push(ImportEntry {
                    alias: alias_token.text().to_owned(),
                    raw_path,
                    full_span: decl.origin(),
                    path_span: SourceSpan::from_range(path_token.text_range()),
                    alias_span: SourceSpan::from_range(alias_token.text_range()),
                });
            }
        }

        for decl in parse.bibliographies() {
            if let Some(path_token) = decl.path_token()
                && let Some(raw_path) = Self::unquote_string(path_token.text())
            {
                self.bib_sources.push(BibSourceEntry {
                    raw_path,
                    full_span: decl.origin(),
                    path_span: SourceSpan::from_range(path_token.text_range()),
                });
                continue;
            }
            for prop in decl.properties() {
                let Some(name) = prop.name() else {
                    continue;
                };
                let Some(value) = prop.value() else {
                    continue;
                };
                if matches!(name.text(), "source" | "sources") {
                    if let Some(token) = value
                        .scalar_token()
                        .filter(|t| t.kind() == SyntaxKind::StringLiteral)
                        && let Some(raw_path) = Self::unquote_string(token.text())
                    {
                        self.bib_sources.push(BibSourceEntry {
                            raw_path,
                            full_span: decl.origin(),
                            path_span: SourceSpan::from_range(token.text_range()),
                        });
                    } else if let Some(list) = value.list() {
                        for item in list.items() {
                            if let Some(token) = item
                                .scalar_token()
                                .filter(|t| t.kind() == SyntaxKind::StringLiteral)
                                && let Some(raw_path) = Self::unquote_string(token.text())
                            {
                                self.bib_sources.push(BibSourceEntry {
                                    raw_path,
                                    full_span: decl.origin(),
                                    path_span: SourceSpan::from_range(token.text_range()),
                                });
                            }
                        }
                    }
                }
            }
        }

        for decl in parse.presets() {
            if let Some(name_token) = decl.name() {
                let name = name_token.text().to_owned();
                let kind = decl
                    .kind_token()
                    .map_or_else(|| "page".to_owned(), |tok| tok.text().to_owned());
                let detail = format!("{kind} preset");
                let documentation = format!("```word-dsl\npreset {name}: {kind}\n```");
                self.presets.push(SymbolEntry {
                    name,
                    detail,
                    documentation,
                    full_span: decl.origin(),
                    name_span: SourceSpan::from_range(name_token.text_range()),
                    symbol_kind: SymbolKind::OBJECT,
                });
            }
        }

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
                SyntaxKind::IncludeDirective => {
                    if let Some(inc) = IncludeDirective::cast(node)
                        && let Some(path_token) = inc.path_token()
                        && let Some(raw_path) = Self::unquote_string(path_token.text())
                    {
                        self.includes.push(IncludeEntry {
                            raw_path,
                            full_span: inc.origin(),
                            path_span: SourceSpan::from_range(path_token.text_range()),
                        });
                    }
                }
                SyntaxKind::Bookmark => {
                    if let Some((name, span)) = Self::bookmark_name(&node) {
                        let preview = node
                            .children()
                            .find(|child| child.kind() == SyntaxKind::InlineSequence)
                            .map(|seq| seq.text().to_string().trim().to_owned())
                            .filter(|text| !text.is_empty());
                        let detail = preview.unwrap_or_else(|| "bookmark".to_owned());
                        self.bookmarks.push(SymbolEntry {
                            name: name.clone(),
                            detail,
                            documentation: format!("Bookmark `@bookmark(\"{name}\")`"),
                            full_span: SourceSpan::from_range(node.text_range()),
                            name_span: span,
                            symbol_kind: SymbolKind::KEY,
                        });
                    }
                }
                SyntaxKind::MathBlock => {
                    if let Some((name, span)) = Self::named_string_arg(&node, "label") {
                        let detail = Self::named_string_arg(&node, "number")
                            .map(|(num, _)| format!("equation {num}"))
                            .unwrap_or_else(|| "equation label".to_owned());
                        self.bookmarks.push(SymbolEntry {
                            name: name.clone(),
                            detail,
                            documentation: format!("Equation label `@math(label: \"{name}\")`"),
                            full_span: SourceSpan::from_range(node.text_range()),
                            name_span: span,
                            symbol_kind: SymbolKind::KEY,
                        });
                    }
                }
                SyntaxKind::Caption => {
                    if let Some((name, span)) = Self::named_string_arg(&node, "label") {
                        let caption_text = node
                            .children()
                            .find(|child| child.kind() == SyntaxKind::InlineSequence)
                            .map(|seq| seq.text().to_string().trim().to_owned())
                            .filter(|text| !text.is_empty());
                        let detail = caption_text
                            .clone()
                            .unwrap_or_else(|| "caption label".to_owned());
                        let doc = match caption_text {
                            Some(title) => {
                                format!("Caption label `@caption(..., label: \"{name}\")[{title}]`")
                            }
                            None => format!("Caption label `@caption(..., label: \"{name}\")`"),
                        };
                        self.bookmarks.push(SymbolEntry {
                            name: name.clone(),
                            detail,
                            documentation: doc,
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
                            documentation: format!(
                                "List identifier `id: \"{id}\"` (usable via `continue_from: \"{id}\"`)"
                            ),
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
