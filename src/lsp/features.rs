use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::str::FromStr;

use lsp_types::{
    Color, ColorInformation, ColorPresentation, DocumentHighlight, DocumentHighlightKind,
    DocumentLink, Documentation, FoldingRange, FoldingRangeKind, InlayHint, InlayHintKind,
    InlayHintLabel, Location, MarkupContent, MarkupKind, ParameterInformation, ParameterLabel,
    PrepareRenameResponse, Range, SemanticToken, SemanticTokenType, SemanticTokens,
    SemanticTokensLegend, SemanticTokensResult, SignatureHelp, SignatureInformation,
    SymbolInformation, SymbolKind, TextEdit, Uri, WorkspaceEdit,
};
use rowan::{NodeOrToken, TextRange, TextSize, TokenAtOffset};

use crate::source::{SourceFile, SourceSpan};
use crate::syntax::{Parse, SyntaxKind, SyntaxNode, SyntaxToken};

use super::index::{DocumentIndex, SourcePositions, WorkspaceContext};

pub(super) struct FeatureEngine;

#[derive(Clone, Debug, Eq, PartialEq)]
enum TargetSymbol {
    Style(String),
    Preset(String),
    Numbering(String),
    DataStore(String),
    Param(String),
    Let(String),
    Callable(String),
    Enum(String),
    Bookmark(String),
    Citation(String),
    ImportAlias(String),
}

struct SemanticTokenSpec {
    line: u32,
    start_char: u32,
    length: u32,
    token_type: u32,
}

impl FeatureEngine {
    pub(super) const SEMANTIC_TOKEN_TYPES: &'static [SemanticTokenType] = &[
        SemanticTokenType::NAMESPACE,   // 0
        SemanticTokenType::TYPE,        // 1
        SemanticTokenType::ENUM,        // 2
        SemanticTokenType::ENUM_MEMBER, // 3
        SemanticTokenType::VARIABLE,    // 4
        SemanticTokenType::PARAMETER,   // 5
        SemanticTokenType::FUNCTION,    // 6
        SemanticTokenType::MACRO,       // 7
        SemanticTokenType::KEYWORD,     // 8
        SemanticTokenType::PROPERTY,    // 9
        SemanticTokenType::STRING,      // 10
        SemanticTokenType::NUMBER,      // 11
        SemanticTokenType::OPERATOR,    // 12
        SemanticTokenType::COMMENT,     // 13
        SemanticTokenType::DECORATOR,   // 14
    ];

    pub(super) fn semantic_tokens_legend() -> SemanticTokensLegend {
        SemanticTokensLegend {
            token_types: Self::SEMANTIC_TOKEN_TYPES.to_vec(),
            token_modifiers: Vec::new(),
        }
    }

    pub(super) fn folding_ranges(
        source: &SourceFile,
        parse: &Parse,
        index: &DocumentIndex,
    ) -> Vec<FoldingRange> {
        let mut ranges = Vec::new();
        let mut seen = HashSet::new();

        for node in parse.syntax().descendants() {
            let kind = match node.kind() {
                SyntaxKind::Preamble => Some(FoldingRangeKind::Region),
                SyntaxKind::Document
                | SyntaxKind::Section
                | SyntaxKind::Header
                | SyntaxKind::Footer
                | SyntaxKind::Table
                | SyntaxKind::TableHeader
                | SyntaxKind::TableRow
                | SyntaxKind::TableCell
                | SyntaxKind::Textbox
                | SyntaxKind::List
                | SyntaxKind::ListItem
                | SyntaxKind::MathBlock
                | SyntaxKind::CodeBlock
                | SyntaxKind::ProseScope
                | SyntaxKind::IfBlock
                | SyntaxKind::ForBlock
                | SyntaxKind::MatchBlock
                | SyntaxKind::BlockCall
                | SyntaxKind::ContentControl
                | SyntaxKind::Comment
                | SyntaxKind::Note
                | SyntaxKind::Metadata
                | SyntaxKind::Settings
                | SyntaxKind::Theme
                | SyntaxKind::Style
                | SyntaxKind::Preset
                | SyntaxKind::Numbering
                | SyntaxKind::DataStore
                | SyntaxKind::Params
                | SyntaxKind::EnumDeclaration
                | SyntaxKind::FunctionDeclaration
                | SyntaxKind::ComponentDeclaration
                | SyntaxKind::Bibliography => Some(FoldingRangeKind::Region),
                _ => None,
            };
            let Some(fold_kind) = kind else {
                continue;
            };
            let span = SourceSpan::from_range(node.text_range());
            let range = SourcePositions::range(source, span);
            if range.end.line > range.start.line && seen.insert((range.start.line, range.end.line))
            {
                ranges.push(FoldingRange {
                    start_line: range.start.line,
                    start_character: None,
                    end_line: range.end.line,
                    end_character: None,
                    kind: Some(fold_kind),
                    collapsed_text: None,
                });
            }
        }

        // Hierarchical Markdown heading folds
        let doc_end_line = SourcePositions::position(source, source.len()).line;
        let headings = &index.headings;
        for (idx, heading) in headings.iter().enumerate() {
            let start_line = SourcePositions::position(source, heading.span.start()).line;
            let mut end_line = doc_end_line;
            for next in &headings[(idx + 1)..] {
                if next.level <= heading.level {
                    let next_line = SourcePositions::position(source, next.span.start()).line;
                    if next_line > start_line {
                        end_line = next_line - 1;
                    }
                    break;
                }
            }
            if end_line > start_line && seen.insert((start_line, end_line)) {
                ranges.push(FoldingRange {
                    start_line,
                    start_character: None,
                    end_line,
                    end_character: None,
                    kind: Some(FoldingRangeKind::Region),
                    collapsed_text: None,
                });
            }
        }

        ranges.sort_by_key(|item| (item.start_line, item.end_line));
        ranges
    }

    pub(super) fn document_colors(source: &SourceFile, parse: &Parse) -> Vec<ColorInformation> {
        let mut colors = Vec::new();
        for element in parse.syntax().descendants_with_tokens() {
            let NodeOrToken::Token(token) = element else {
                continue;
            };
            if token.kind() != SyntaxKind::ColorLiteral {
                continue;
            }
            let Some(color) = Self::parse_hex_color(token.text()) else {
                continue;
            };
            let range = SourcePositions::range(source, SourceSpan::from_range(token.text_range()));
            colors.push(ColorInformation { range, color });
        }
        colors
    }

    pub(super) fn color_presentations(color: Color, range: Range) -> Vec<ColorPresentation> {
        let r = (color.red.clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (color.green.clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (color.blue.clamp(0.0, 1.0) * 255.0).round() as u8;
        let hex = format!("#{r:02X}{g:02X}{b:02X}");
        vec![ColorPresentation {
            label: hex.clone(),
            text_edit: Some(TextEdit {
                range,
                new_text: hex,
            }),
            additional_text_edits: None,
        }]
    }

    pub(super) fn document_links<F>(
        source: &SourceFile,
        parse: &Parse,
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
        declaring_rel: &str,
        resolve_asset_uri: F,
    ) -> Vec<DocumentLink>
    where
        F: Fn(&str) -> Option<Uri>,
    {
        let mut links = Vec::new();

        for imp in &index.imports {
            if let Some(ext) = workspace.resolve_import(&imp.alias) {
                links.push(DocumentLink {
                    range: Self::unquoted_span_range(source, imp.path_span),
                    target: Some(ext.uri.clone()),
                    tooltip: Some(format!("Open module `{}`", ext.relative_path)),
                    data: None,
                });
            }
        }

        for inc in &index.includes {
            if let Some(ext) = workspace.resolve_include_by_raw_path(declaring_rel, &inc.raw_path) {
                links.push(DocumentLink {
                    range: Self::unquoted_span_range(source, inc.path_span),
                    target: Some(ext.uri.clone()),
                    tooltip: Some(format!("Open included chapter `{}`", ext.relative_path)),
                    data: None,
                });
            }
        }

        for bib in &index.bib_sources {
            if let Some(file) = workspace.resolve_bib_file_by_raw_path(declaring_rel, &bib.raw_path)
            {
                links.push(DocumentLink {
                    range: Self::unquoted_span_range(source, bib.path_span),
                    target: Some(file.uri.clone()),
                    tooltip: Some(format!(
                        "Open bibliography `{}` ({} entries)",
                        file.relative_path, file.entry_count
                    )),
                    data: None,
                });
            }
        }

        for node in parse.syntax().descendants() {
            match node.kind() {
                SyntaxKind::Image => {
                    if let Some((raw, span)) = Self::named_or_first_string_arg(&node, "source")
                        && let Some(uri) = resolve_asset_uri(&raw)
                    {
                        links.push(DocumentLink {
                            range: Self::unquoted_span_range(source, span),
                            target: Some(uri),
                            tooltip: Some(format!("Open image asset `{raw}`")),
                            data: None,
                        });
                    }
                }
                SyntaxKind::Link => {
                    if let Some((raw, span)) = Self::named_or_first_string_arg(&node, "url")
                        && (raw.starts_with("http://")
                            || raw.starts_with("https://")
                            || raw.starts_with("mailto:")
                            || raw.starts_with("tel:"))
                        && let Ok(uri) = Uri::from_str(&raw)
                    {
                        links.push(DocumentLink {
                            range: Self::unquoted_span_range(source, span),
                            target: Some(uri),
                            tooltip: Some(format!("Open link `{raw}`")),
                            data: None,
                        });
                    }
                }
                _ => {}
            }
        }

        links
    }

    pub(super) fn inlay_hints(
        source: &SourceFile,
        parse: &Parse,
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
        visible_range: Range,
    ) -> Vec<InlayHint> {
        let mut hints = Vec::new();

        for node in parse.syntax().descendants() {
            let span = SourceSpan::from_range(node.text_range());
            let range = SourcePositions::range(source, span);
            if range.end.line < visible_range.start.line
                || range.start.line > visible_range.end.line
            {
                continue;
            }

            match node.kind() {
                SyntaxKind::DotVariantExpression => {
                    let raw = node.text().to_string();
                    let variant = raw.trim().trim_start_matches('.');
                    if let Some(pt) = Self::chinese_font_size_pt(variant) {
                        hints.push(InlayHint {
                            position: range.end,
                            label: InlayHintLabel::String(format!(": {pt}")),
                            kind: Some(InlayHintKind::TYPE),
                            text_edits: None,
                            tooltip: Some(lsp_types::InlayHintTooltip::String(format!(
                                "Chinese font size `.{variant}` = {pt}"
                            ))),
                            padding_left: Some(false),
                            padding_right: Some(false),
                            data: None,
                        });
                    }
                }
                SyntaxKind::FieldCall => {
                    let name = Self::field_call_name(&node);
                    if matches!(name.as_deref(), Some("ref" | "page_ref"))
                        && let Some((target, arg_span)) =
                            Self::named_or_first_string_arg(&node, "name")
                        && let Some(preview) = Self::bookmark_preview(&target, index, workspace)
                    {
                        hints.push(InlayHint {
                            position: SourcePositions::position(source, arg_span.end()),
                            label: InlayHintLabel::String(format!(" → {preview}")),
                            kind: Some(InlayHintKind::TYPE),
                            text_edits: None,
                            tooltip: None,
                            padding_left: Some(false),
                            padding_right: Some(false),
                            data: None,
                        });
                    }
                }
                SyntaxKind::Link => {
                    if let Some((target, arg_span)) = Self::named_string_arg(&node, "bookmark")
                        && let Some(preview) = Self::bookmark_preview(&target, index, workspace)
                    {
                        hints.push(InlayHint {
                            position: SourcePositions::position(source, arg_span.end()),
                            label: InlayHintLabel::String(format!(" → {preview}")),
                            kind: Some(InlayHintKind::TYPE),
                            text_edits: None,
                            tooltip: None,
                            padding_left: Some(false),
                            padding_right: Some(false),
                            data: None,
                        });
                    }
                }
                SyntaxKind::Cite => {
                    for (key, key_span) in Self::all_string_args(&node) {
                        if let Some(bib) = workspace.find_bib_entry(&key) {
                            let author = bib.entry.short_author_citation();
                            let summary = match bib.entry.year_text() {
                                Some(year) if !author.is_empty() => format!(" → {author}, {year}"),
                                Some(year) => format!(" → {year}"),
                                None if !author.is_empty() => format!(" → {author}"),
                                None => {
                                    format!(" → {}", Self::truncate_chars(&bib.entry.title, 24))
                                }
                            };
                            hints.push(InlayHint {
                                position: SourcePositions::position(source, key_span.end()),
                                label: InlayHintLabel::String(summary),
                                kind: Some(InlayHintKind::TYPE),
                                text_edits: None,
                                tooltip: Some(lsp_types::InlayHintTooltip::String(
                                    bib.entry.title.clone(),
                                )),
                                padding_left: Some(false),
                                padding_right: Some(false),
                                data: None,
                            });
                        }
                    }
                }
                _ => {}
            }
        }

        hints
    }

    pub(super) fn signature_help(
        source: &SourceFile,
        parse: &Parse,
        offset: u32,
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
    ) -> Option<SignatureHelp> {
        let token = Self::token_at_offset(parse, offset)?;
        let arg_list = token
            .parent_ancestors()
            .find(|node| node.kind() == SyntaxKind::ArgumentList)?;
        let parent = arg_list.parent()?;

        let (label, doc, params) = Self::signature_for_call(&parent, index, workspace)?;

        let active_param = Self::active_parameter_index(&arg_list, offset, &params, source.text());
        let param_infos: Vec<ParameterInformation> = params
            .iter()
            .map(|p| ParameterInformation {
                label: ParameterLabel::Simple(p.clone()),
                documentation: None,
            })
            .collect();

        Some(SignatureHelp {
            signatures: vec![SignatureInformation {
                label,
                documentation: Some(Documentation::MarkupContent(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: doc,
                })),
                parameters: Some(param_infos),
                active_parameter: active_param,
            }],
            active_signature: Some(0),
            active_parameter: active_param,
        })
    }

    pub(super) fn document_highlights(
        source: &SourceFile,
        parse: &Parse,
        offset: u32,
    ) -> Option<Vec<DocumentHighlight>> {
        let (target, _) = Self::target_symbol_at(parse, offset)?;
        let spans = Self::collect_symbol_occurrences(parse, &target);
        if spans.is_empty() {
            return None;
        }
        Some(
            spans
                .into_iter()
                .map(|(span, is_write)| DocumentHighlight {
                    range: SourcePositions::range(source, span),
                    kind: Some(if is_write {
                        DocumentHighlightKind::WRITE
                    } else {
                        DocumentHighlightKind::READ
                    }),
                })
                .collect(),
        )
    }

    pub(super) fn references(
        current_uri: &Uri,
        current_source: &SourceFile,
        current_parse: &Parse,
        offset: u32,
        workspace: &WorkspaceContext,
        open_docs: &[(Uri, String)],
        include_declaration: bool,
    ) -> Option<Vec<Location>> {
        let (target, _) = Self::target_symbol_at(current_parse, offset)?;
        let mut locations = Vec::new();
        let mut seen_uris: HashSet<String> = HashSet::new();

        seen_uris.insert(current_uri.as_str().to_owned());
        for (span, is_decl) in Self::collect_symbol_occurrences(current_parse, &target) {
            if include_declaration || !is_decl {
                locations.push(Location {
                    uri: current_uri.clone(),
                    range: SourcePositions::range(current_source, span),
                });
            }
        }

        let mut external_sources: Vec<(Uri, String)> = Vec::new();
        for ext in workspace.imports.values() {
            external_sources.push((ext.uri.clone(), ext.source.clone()));
        }
        for ext in &workspace.includes {
            external_sources.push((ext.uri.clone(), ext.source.clone()));
        }
        if let Some(parent) = &workspace.inherited_parent {
            external_sources.push((parent.uri.clone(), parent.source.clone()));
        }
        for (uri, text) in open_docs {
            external_sources.push((uri.clone(), text.clone()));
        }

        for (uri, text) in external_sources {
            if !seen_uris.insert(uri.as_str().to_owned()) {
                continue;
            }
            let Some(sf) = SourceFile::new(&text) else {
                continue;
            };
            let ext_parse = Parse::new(sf.text());
            for (span, is_decl) in Self::collect_symbol_occurrences(&ext_parse, &target) {
                if include_declaration || !is_decl {
                    locations.push(Location {
                        uri: uri.clone(),
                        range: SourcePositions::range(&sf, span),
                    });
                }
            }
        }

        Some(locations)
    }

    pub(super) fn prepare_rename(
        source: &SourceFile,
        parse: &Parse,
        offset: u32,
    ) -> Option<PrepareRenameResponse> {
        let (target, span) = Self::target_symbol_at(parse, offset)?;
        let placeholder = match target {
            TargetSymbol::Style(n)
            | TargetSymbol::Preset(n)
            | TargetSymbol::Numbering(n)
            | TargetSymbol::DataStore(n)
            | TargetSymbol::Param(n)
            | TargetSymbol::Let(n)
            | TargetSymbol::Callable(n)
            | TargetSymbol::Enum(n)
            | TargetSymbol::Bookmark(n)
            | TargetSymbol::ImportAlias(n) => n,
            TargetSymbol::Citation(_) => return None,
        };
        Some(PrepareRenameResponse::RangeWithPlaceholder {
            range: SourcePositions::range(source, span),
            placeholder,
        })
    }

    pub(super) fn rename(
        current_uri: &Uri,
        current_source: &SourceFile,
        current_parse: &Parse,
        offset: u32,
        new_name: &str,
        workspace: &WorkspaceContext,
        open_docs: &[(Uri, String)],
    ) -> Option<WorkspaceEdit> {
        if new_name.trim().is_empty() {
            return None;
        }
        let (target, _) = Self::target_symbol_at(current_parse, offset)?;
        if matches!(target, TargetSymbol::Citation(_)) {
            return None;
        }
        let locs = Self::references(
            current_uri,
            current_source,
            current_parse,
            offset,
            workspace,
            open_docs,
            true,
        )?;
        #[allow(clippy::mutable_key_type)]
        let mut changes: HashMap<Uri, Vec<TextEdit>> = HashMap::new();
        for loc in locs {
            changes.entry(loc.uri).or_default().push(TextEdit {
                range: loc.range,
                new_text: new_name.to_owned(),
            });
        }
        Some(WorkspaceEdit {
            changes: Some(changes),
            ..WorkspaceEdit::default()
        })
    }

    pub(super) fn semantic_tokens_full(
        source: &SourceFile,
        parse: &Parse,
        index: &DocumentIndex,
    ) -> SemanticTokensResult {
        let mut raw = Vec::new();
        for element in parse.syntax().descendants_with_tokens() {
            let NodeOrToken::Token(token) = element else {
                continue;
            };
            let Some(token_type) = Self::classify_semantic_token(&token, index) else {
                continue;
            };
            Self::push_token_specs(source, &token, token_type, &mut raw);
        }

        raw.sort_by_key(|t| (t.line, t.start_char));
        let mut data = Vec::with_capacity(raw.len());
        let mut prev_line = 0_u32;
        let mut prev_start = 0_u32;
        for spec in raw {
            if spec.length == 0 {
                continue;
            }
            let delta_line = spec.line.saturating_sub(prev_line);
            let delta_start = if delta_line == 0 {
                spec.start_char.saturating_sub(prev_start)
            } else {
                spec.start_char
            };
            data.push(SemanticToken {
                delta_line,
                delta_start,
                length: spec.length,
                token_type: spec.token_type,
                token_modifiers_bitset: 0,
            });
            prev_line = spec.line;
            prev_start = spec.start_char;
        }

        SemanticTokensResult::Tokens(SemanticTokens {
            result_id: None,
            data,
        })
    }

    #[allow(deprecated)]
    pub(super) fn workspace_symbols(query: &str, docs: &[(Uri, String)]) -> Vec<SymbolInformation> {
        let needle = query.trim().to_lowercase();
        let mut out = Vec::new();
        for (uri, text) in docs {
            let Some(sf) = SourceFile::new(text) else {
                continue;
            };
            let parse = Parse::new(sf.text());
            let index = DocumentIndex::build(&parse);
            let container = Path::new(uri.as_str())
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_owned);

            let entries = index
                .styles
                .iter()
                .chain(index.presets.iter())
                .chain(index.components.iter())
                .chain(index.functions.iter())
                .chain(index.params.iter())
                .chain(index.numberings.iter())
                .chain(index.bookmarks.iter());
            for entry in entries {
                if needle.is_empty() || entry.name.to_lowercase().contains(&needle) {
                    out.push(SymbolInformation {
                        name: entry.name.clone(),
                        kind: entry.symbol_kind,
                        tags: None,
                        deprecated: None,
                        location: Location {
                            uri: uri.clone(),
                            range: SourcePositions::range(&sf, entry.name_span),
                        },
                        container_name: container.clone(),
                    });
                }
            }
            for heading in &index.headings {
                if needle.is_empty() || heading.title.to_lowercase().contains(&needle) {
                    out.push(SymbolInformation {
                        name: heading.title.clone(),
                        kind: SymbolKind::STRING,
                        tags: None,
                        deprecated: None,
                        location: Location {
                            uri: uri.clone(),
                            range: SourcePositions::range(&sf, heading.span),
                        },
                        container_name: container.clone(),
                    });
                }
            }
        }
        out
    }

    fn parse_hex_color(raw: &str) -> Option<Color> {
        let hex = raw.strip_prefix('#')?;
        if hex.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Color {
            red: f32::from(r) / 255.0,
            green: f32::from(g) / 255.0,
            blue: f32::from(b) / 255.0,
            alpha: 1.0,
        })
    }

    fn unquoted_span_range(source: &SourceFile, span: SourceSpan) -> Range {
        SourcePositions::range(source, Self::inner_string_span(span))
    }

    fn named_string_arg(node: &SyntaxNode, expected: &str) -> Option<(String, SourceSpan)> {
        let arg_list = node
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)?;
        for arg in arg_list
            .children()
            .filter(|child| child.kind() == SyntaxKind::NamedArgument)
        {
            let name = arg
                .children_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .find(|tok| tok.kind() == SyntaxKind::Identifier)?;
            if name.text() != expected {
                continue;
            }
            let str_tok = arg
                .descendants_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .find(|tok| tok.kind() == SyntaxKind::StringLiteral)?;
            let value = DocumentIndex::unquote_string(str_tok.text())?;
            return Some((value, SourceSpan::from_range(str_tok.text_range())));
        }
        None
    }

    fn named_or_first_string_arg(
        node: &SyntaxNode,
        expected: &str,
    ) -> Option<(String, SourceSpan)> {
        if let Some(found) = Self::named_string_arg(node, expected) {
            return Some(found);
        }
        let arg_list = node
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)?;
        let first_pos = arg_list
            .children()
            .find(|child| child.kind() == SyntaxKind::PositionalArgument)?;
        let str_tok = first_pos
            .descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|tok| tok.kind() == SyntaxKind::StringLiteral)?;
        let value = DocumentIndex::unquote_string(str_tok.text())?;
        Some((value, SourceSpan::from_range(str_tok.text_range())))
    }

    fn all_string_args(node: &SyntaxNode) -> Vec<(String, SourceSpan)> {
        let mut out = Vec::new();
        let Some(arg_list) = node
            .children()
            .find(|child| child.kind() == SyntaxKind::ArgumentList)
        else {
            return out;
        };
        for element in arg_list.descendants_with_tokens() {
            let NodeOrToken::Token(tok) = element else {
                continue;
            };
            if tok.kind() == SyntaxKind::StringLiteral
                && let Some(val) = DocumentIndex::unquote_string(tok.text())
            {
                out.push((val, SourceSpan::from_range(tok.text_range())));
            }
        }
        out
    }

    fn field_call_name(node: &SyntaxNode) -> Option<String> {
        let mut idents = node
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|tok| tok.kind() == SyntaxKind::Identifier);
        let first = idents.next()?;
        let second = idents.next();
        Some(second.map_or_else(|| first.text().to_owned(), |tok| tok.text().to_owned()))
    }

    fn chinese_font_size_pt(variant: &str) -> Option<&'static str> {
        match variant {
            "初号" => Some("42pt"),
            "小初" => Some("36pt"),
            "一号" => Some("26pt"),
            "小一" => Some("24pt"),
            "二号" => Some("22pt"),
            "小二" => Some("18pt"),
            "三号" => Some("16pt"),
            "小三" => Some("15pt"),
            "四号" => Some("14pt"),
            "小四" => Some("12pt"),
            "五号" => Some("10.5pt"),
            "小五" => Some("9pt"),
            "六号" => Some("7.5pt"),
            "小六" => Some("6.5pt"),
            "七号" => Some("5.5pt"),
            "八号" => Some("5pt"),
            _ => None,
        }
    }

    fn bookmark_preview(
        name: &str,
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
    ) -> Option<String> {
        let entry = index
            .find_bookmark(name)
            .or_else(|| workspace.find_bookmark(name).map(|(_, e)| e))?;
        let text = entry.detail.trim();
        if text.is_empty() || matches!(text, "bookmark" | "caption label" | "equation label") {
            return None;
        }
        Some(Self::truncate_chars(text, 28))
    }

    fn truncate_chars(text: &str, max_chars: usize) -> String {
        let mut out = String::new();
        for (i, ch) in text.chars().enumerate() {
            if i >= max_chars {
                out.push('…');
                break;
            }
            out.push(ch);
        }
        out
    }

    fn token_at_offset(parse: &Parse, offset: u32) -> Option<SyntaxToken> {
        let root = parse.syntax();
        let len: u32 = root.text_range().end().into();
        let clamped = offset.min(len);
        match root.token_at_offset(TextSize::from(clamped)) {
            TokenAtOffset::None => None,
            TokenAtOffset::Single(tok) => Some(tok),
            TokenAtOffset::Between(left, right) => {
                if matches!(
                    right.kind(),
                    SyntaxKind::Identifier | SyntaxKind::StringLiteral | SyntaxKind::ColorLiteral
                ) {
                    Some(right)
                } else {
                    Some(left)
                }
            }
        }
    }

    fn signature_for_call(
        parent: &SyntaxNode,
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
    ) -> Option<(String, String, Vec<String>)> {
        match parent.kind() {
            SyntaxKind::Paragraph => Some(Self::builtin_sig(
                "@p",
                &[
                    "style: ParagraphStyle",
                    "alignment: Alignment",
                    "spacing: Spacing",
                    "indentation: Indentation",
                    "keep_with_next: bool",
                    "keep_together: bool",
                    "widow_control: bool",
                    "page_break_before: bool",
                    "snap_to_grid: bool",
                    "borders: Borders",
                    "shading: Shading",
                    "tabs: list<TabStop>",
                ],
                "Explicit styled paragraph block.",
            )),
            SyntaxKind::Section => Some(Self::builtin_sig(
                "@section",
                &[
                    "page: PageSetup",
                    "break_type: SectionBreak",
                    "different_first_page: bool",
                    "page_numbering: PageNumbering",
                    "doc_grid: DocumentGrid",
                    "columns: Columns",
                    "line_numbering: LineNumbering",
                    "prose_style: ParagraphStyle",
                ],
                "Document section with independent page setup, headers/footers, numbering, and grid.",
            )),
            SyntaxKind::Table => Some(Self::builtin_sig(
                "@table",
                &[
                    "columns: list<Width>",
                    "style: TableStyle",
                    "layout: .fixed | .autofit",
                    "width: Length | Percent | .auto",
                    "alignment: .start | .center | .end",
                    "cell_margins: Margins",
                    "borders: TableBorders",
                    "shading: Shading",
                ],
                "Typed Word table (`@thead`, `@row`, `@cell`).",
            )),
            SyntaxKind::Image => Some(Self::builtin_sig(
                "@image",
                &[
                    "source: string",
                    "size: { width?, height? }",
                    "alt: string",
                    "alignment: .left | .center | .right",
                    "keep_with_next: bool",
                ],
                "Inline or block image embedded from the configured asset root.",
            )),
            SyntaxKind::Textbox => Some(Self::builtin_sig(
                "@textbox",
                &[
                    "width: Length",
                    "height: Length",
                    "x: SignedLength",
                    "y: SignedLength",
                    "horizontal_relative_to: Anchor",
                    "vertical_relative_to: Anchor",
                    "wrap: WrapMode",
                    "margins: Margins",
                    "text_direction: TextDirection",
                    "vertical_alignment: .top | .center | .bottom",
                    "fill: Color | .none",
                    "border: Border | .none",
                ],
                "Floating DrawingML textbox with independent story body.",
            )),
            SyntaxKind::MathBlock | SyntaxKind::InlineMath => Some(Self::builtin_sig(
                "@math",
                &[
                    "number: string",
                    "label: string",
                    "size: FontSize",
                    "spacing: Spacing",
                    "expr: string",
                ],
                "Native OOXML OMML math equation (LaTeX syntax).",
            )),
            SyntaxKind::CodeBlock => Some(Self::builtin_sig(
                "@code",
                &[
                    "lang: string",
                    "line_numbers: bool",
                    "start_line: int",
                    "theme: .light | .mono | .dark",
                    "title: string",
                    "highlight_lines: list<int>",
                    "font: FontFamily",
                    "size: FontSize",
                    "tab_width: int",
                    "source: string",
                ],
                "Typst-inspired syntax-highlighted native Word code block.",
            )),
            SyntaxKind::List => Some(Self::builtin_sig(
                "@list",
                &[
                    "numbering: Numbering",
                    "format: NumberingFormat",
                    "start: int",
                    "id: string",
                    "continue_from: string",
                ],
                "Single-level or multilevel list block.",
            )),
            SyntaxKind::Span => Some(Self::builtin_sig(
                "@span",
                &[
                    "style: CharacterStyle",
                    "family: FontFamily",
                    "size: FontSize",
                    "bold: bool",
                    "italic: bool",
                    "underline: Underline",
                    "color: Color",
                    "spacing: SignedLength",
                    "kerning: Length",
                    "baseline: .normal | .superscript | .subscript",
                    "fit_width: Length",
                ],
                "Inline run formatting span.",
            )),
            SyntaxKind::InlineSymbol => Some(Self::builtin_sig(
                "@symbol",
                &["font: string", "char: string"],
                "Font-specific OOXML `<w:sym>` glyph (e.g. `Wingdings 2`, `F052`).",
            )),
            SyntaxKind::Caption => Some(Self::builtin_sig(
                "@caption",
                &[
                    "kind: .figure | .table | .equation",
                    "label: string",
                    "style: ParagraphStyle",
                    "chapter_prefix: bool",
                ],
                "Auto-numbered caption with native Word `SEQ` field and bookmark label.",
            )),
            SyntaxKind::Cite => Some(Self::builtin_sig(
                "@cite",
                &["keys...: string", "style: CitationStyle"],
                "Bibliography citation referencing BibTeX / CSL-JSON keys.",
            )),
            SyntaxKind::BibliographyBlock => Some(Self::builtin_sig(
                "@bibliography",
                &[
                    "style: .gb_t_7714 | .ieee | .apa",
                    "entry_style: ParagraphStyle",
                ],
                "Renders formatted references for all cited works.",
            )),
            SyntaxKind::ProseScope => Some(Self::builtin_sig(
                "@prose",
                &["style: ParagraphStyle"],
                "Sets the default paragraph style for bare prose paragraphs inside `{ ... }`.",
            )),
            SyntaxKind::Toc => Some(Self::builtin_sig(
                "@word.toc",
                &[
                    "levels: start..=end",
                    "include_page_numbers: bool",
                    "hyperlinks: bool",
                ],
                "Word Table of Contents field (`TOC`).",
            )),
            SyntaxKind::Link => Some(Self::builtin_sig(
                "@link",
                &["url: string", "bookmark: string", "tooltip: string"],
                "External URL or internal bookmark hyperlink.",
            )),
            SyntaxKind::Bookmark => Some(Self::builtin_sig(
                "@bookmark",
                &["name: string"],
                "Named bookmark target for `@word.ref`, `@word.page_ref`, and `@link`.",
            )),
            SyntaxKind::Comment => Some(Self::builtin_sig(
                "@comment",
                &["author: string", "initials: string", "date: string"],
                "Word review comment attached to inline anchor text.",
            )),
            SyntaxKind::FieldCall => {
                let name = Self::field_call_name(parent)?;
                match name.as_str() {
                    "style_ref" => Some(Self::builtin_sig(
                        "@word.style_ref",
                        &["style: ParagraphStyle", "number: bool"],
                        "Dynamic `STYLEREF` field for headers/footers.",
                    )),
                    "ref" => Some(Self::builtin_sig(
                        "@word.ref",
                        &["name: string"],
                        "Cross-reference `REF` field to a bookmark or caption label.",
                    )),
                    "page_ref" => Some(Self::builtin_sig(
                        "@word.page_ref",
                        &["name: string"],
                        "Page-number cross-reference `PAGEREF` field.",
                    )),
                    _ => None,
                }
            }
            SyntaxKind::BlockCall | SyntaxKind::CallExpression => {
                let idents: Vec<String> = parent
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .filter(|tok| tok.kind() == SyntaxKind::Identifier)
                    .map(|tok| tok.text().to_owned())
                    .collect();
                let entry = match idents.as_slice() {
                    [name] => index
                        .components
                        .iter()
                        .chain(index.functions.iter())
                        .find(|e| e.name == *name)
                        .or_else(|| {
                            workspace.inherited_parent.as_ref().and_then(|p| {
                                p.index
                                    .components
                                    .iter()
                                    .chain(p.index.functions.iter())
                                    .find(|e| e.name == *name)
                            })
                        }),
                    [alias, member] => workspace.resolve_import(alias).and_then(|ext| {
                        ext.index
                            .components
                            .iter()
                            .chain(ext.index.functions.iter())
                            .find(|e| e.name == *member)
                    }),
                    _ => None,
                }?;
                let parsed_params = Self::extract_params_from_signature(&entry.detail);
                Some((
                    entry.detail.clone(),
                    entry.documentation.clone(),
                    parsed_params,
                ))
            }
            _ => None,
        }
    }

    fn builtin_sig(name: &str, params: &[&str], doc: &str) -> (String, String, Vec<String>) {
        let param_vec: Vec<String> = params.iter().map(|s| (*s).to_owned()).collect();
        let label = format!("{name}({})", params.join(", "));
        (label, doc.to_owned(), param_vec)
    }

    fn extract_params_from_signature(sig: &str) -> Vec<String> {
        let Some(start) = sig.find('(') else {
            return Vec::new();
        };
        let Some(end) = sig.rfind(')') else {
            return Vec::new();
        };
        if end <= start + 1 {
            return Vec::new();
        }
        sig[(start + 1)..end]
            .split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    }

    fn active_parameter_index(
        arg_list: &SyntaxNode,
        offset: u32,
        params: &[String],
        text: &str,
    ) -> Option<u32> {
        // Check if cursor is inside a named argument `key: ...`
        for arg in arg_list
            .children()
            .filter(|c| c.kind() == SyntaxKind::NamedArgument)
        {
            let range = arg.text_range();
            let start: u32 = range.start().into();
            let end: u32 = range.end().into();
            if offset >= start
                && offset <= end
                && let Some(name_tok) = arg
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .find(|t| t.kind() == SyntaxKind::Identifier)
            {
                let key = name_tok.text();
                if let Some(idx) = params
                    .iter()
                    .position(|p| p.split(':').next().map(str::trim) == Some(key))
                {
                    return Some(idx as u32);
                }
            }
        }
        // Fallback: count top-level commas before offset inside arg_list
        let list_start: usize = arg_list.text_range().start().into();
        let cursor = (offset as usize).min(text.len());
        if cursor <= list_start {
            return Some(0);
        }
        let slice = &text[list_start..cursor];
        let mut depth = 0_i32;
        let mut in_str = false;
        let mut escaped = false;
        let mut commas = 0_u32;
        for ch in slice.chars() {
            if in_str {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_str = false;
                }
                continue;
            }
            match ch {
                '"' => in_str = true,
                '(' | '{' | '[' => depth += 1,
                ')' | '}' | ']' => depth = (depth - 1).max(0),
                ',' if depth == 1 => commas += 1,
                _ => {}
            }
        }
        if params.is_empty() {
            None
        } else {
            Some(commas.min((params.len() - 1) as u32))
        }
    }

    fn target_symbol_at(parse: &Parse, offset: u32) -> Option<(TargetSymbol, SourceSpan)> {
        let token = Self::token_at_offset(parse, offset)?;
        if token.kind() == SyntaxKind::StringLiteral {
            let value = DocumentIndex::unquote_string(token.text())?;
            let raw_span = SourceSpan::from_range(token.text_range());
            let inner_span = Self::inner_string_span(raw_span);
            for anc in token.parent_ancestors() {
                match anc.kind() {
                    SyntaxKind::Bookmark => {
                        return Some((TargetSymbol::Bookmark(value), inner_span));
                    }
                    SyntaxKind::MathBlock | SyntaxKind::Caption => {
                        if Self::is_inside_named_arg(&token, "label") {
                            return Some((TargetSymbol::Bookmark(value), inner_span));
                        }
                    }
                    SyntaxKind::FieldCall => {
                        if matches!(
                            Self::field_call_name(&anc).as_deref(),
                            Some("ref" | "page_ref")
                        ) {
                            return Some((TargetSymbol::Bookmark(value), inner_span));
                        }
                    }
                    SyntaxKind::Link => {
                        if Self::is_inside_named_arg(&token, "bookmark") {
                            return Some((TargetSymbol::Bookmark(value), inner_span));
                        }
                    }
                    SyntaxKind::Cite => {
                        return Some((TargetSymbol::Citation(value), inner_span));
                    }
                    _ => {}
                }
            }
            return None;
        }

        if token.kind() != SyntaxKind::Identifier {
            return None;
        }
        let name = token.text().to_owned();
        let span = SourceSpan::from_range(token.text_range());
        let parent = token.parent()?;

        match parent.kind() {
            SyntaxKind::Style => Some((TargetSymbol::Style(name), span)),
            SyntaxKind::Preset => Some((TargetSymbol::Preset(name), span)),
            SyntaxKind::Numbering => Some((TargetSymbol::Numbering(name), span)),
            SyntaxKind::DataStore => Some((TargetSymbol::DataStore(name), span)),
            SyntaxKind::ParamProperty => Some((TargetSymbol::Param(name), span)),
            SyntaxKind::LetDeclaration => Some((TargetSymbol::Let(name), span)),
            SyntaxKind::FunctionDeclaration | SyntaxKind::ComponentDeclaration => {
                Some((TargetSymbol::Callable(name), span))
            }
            SyntaxKind::EnumDeclaration => Some((TargetSymbol::Enum(name), span)),
            SyntaxKind::Import => Some((TargetSymbol::ImportAlias(name), span)),
            SyntaxKind::QualifiedNameExpression
            | SyntaxKind::BlockCall
            | SyntaxKind::CallExpression => {
                let parts: Vec<(String, SourceSpan)> = parent
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .filter(|t| t.kind() == SyntaxKind::Identifier)
                    .map(|t| (t.text().to_owned(), SourceSpan::from_range(t.text_range())))
                    .collect();
                let pos = parts.iter().position(|(_, s)| *s == span)?;
                match parts.as_slice() {
                    [(ns, _), (member, _)] if pos == 1 => match ns.as_str() {
                        "styles" => Some((TargetSymbol::Style(member.clone()), span)),
                        "presets" => Some((TargetSymbol::Preset(member.clone()), span)),
                        "numbering" => Some((TargetSymbol::Numbering(member.clone()), span)),
                        "data_stores" => Some((TargetSymbol::DataStore(member.clone()), span)),
                        "params" => Some((TargetSymbol::Param(member.clone()), span)),
                        _ => Some((TargetSymbol::Callable(member.clone()), span)),
                    },
                    [(alias, _), (_, _)]
                        if pos == 0
                            && !matches!(
                                alias.as_str(),
                                "styles"
                                    | "presets"
                                    | "numbering"
                                    | "data_stores"
                                    | "params"
                                    | "word"
                                    | "theme"
                            ) =>
                    {
                        Some((TargetSymbol::ImportAlias(alias.clone()), span))
                    }
                    [(alias, _), (ns, _), (member, _)] => {
                        if pos == 0 {
                            Some((TargetSymbol::ImportAlias(alias.clone()), span))
                        } else if pos == 2 {
                            match ns.as_str() {
                                "styles" => Some((TargetSymbol::Style(member.clone()), span)),
                                "presets" => Some((TargetSymbol::Preset(member.clone()), span)),
                                "numbering" => {
                                    Some((TargetSymbol::Numbering(member.clone()), span))
                                }
                                "data_stores" => {
                                    Some((TargetSymbol::DataStore(member.clone()), span))
                                }
                                _ => None,
                            }
                        } else {
                            None
                        }
                    }
                    [(single, _)] => Some((TargetSymbol::Callable(single.clone()), span)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn is_inside_named_arg(token: &SyntaxToken, expected: &str) -> bool {
        let Some(named) = token
            .parent_ancestors()
            .find(|n| n.kind() == SyntaxKind::NamedArgument)
        else {
            return false;
        };
        named
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|t| t.kind() == SyntaxKind::Identifier)
            .is_some_and(|t| t.text() == expected)
    }

    fn collect_symbol_occurrences(parse: &Parse, target: &TargetSymbol) -> Vec<(SourceSpan, bool)> {
        let mut results = Vec::new();
        for node in parse.syntax().descendants() {
            match (target, node.kind()) {
                (TargetSymbol::Style(want), SyntaxKind::Style) => {
                    if let Some(tok) = Self::nth_ident(&node, 1)
                        && tok.text() == want
                    {
                        results.push((SourceSpan::from_range(tok.text_range()), true));
                    }
                }
                (TargetSymbol::Preset(want), SyntaxKind::Preset) => {
                    if let Some(tok) = Self::nth_ident(&node, 1)
                        && tok.text() == want
                    {
                        results.push((SourceSpan::from_range(tok.text_range()), true));
                    }
                }
                (TargetSymbol::Numbering(want), SyntaxKind::Numbering) => {
                    if let Some(tok) = Self::nth_ident(&node, 1)
                        && tok.text() == want
                    {
                        results.push((SourceSpan::from_range(tok.text_range()), true));
                    }
                }
                (TargetSymbol::DataStore(want), SyntaxKind::DataStore) => {
                    if let Some(tok) = Self::nth_ident(&node, 1)
                        && tok.text() == want
                    {
                        results.push((SourceSpan::from_range(tok.text_range()), true));
                    }
                }
                (TargetSymbol::Param(want), SyntaxKind::ParamProperty) => {
                    if let Some(tok) = Self::nth_ident(&node, 0)
                        && tok.text() == want
                    {
                        results.push((SourceSpan::from_range(tok.text_range()), true));
                    }
                }
                (TargetSymbol::Let(want), SyntaxKind::LetDeclaration) => {
                    if let Some(tok) = Self::nth_ident(&node, 1)
                        && tok.text() == want
                    {
                        results.push((SourceSpan::from_range(tok.text_range()), true));
                    }
                }
                (
                    TargetSymbol::Callable(want),
                    SyntaxKind::FunctionDeclaration | SyntaxKind::ComponentDeclaration,
                ) => {
                    if let Some(tok) = Self::nth_ident(&node, 1)
                        && tok.text() == want
                    {
                        results.push((SourceSpan::from_range(tok.text_range()), true));
                    }
                }
                (TargetSymbol::Enum(want), SyntaxKind::EnumDeclaration) => {
                    if let Some(tok) = Self::nth_ident(&node, 1)
                        && tok.text() == want
                    {
                        results.push((SourceSpan::from_range(tok.text_range()), true));
                    }
                }
                (TargetSymbol::ImportAlias(want), SyntaxKind::Import) => {
                    if let Some(tok) = Self::last_ident(&node)
                        && tok.text() == want
                    {
                        results.push((SourceSpan::from_range(tok.text_range()), true));
                    }
                }
                (
                    _,
                    SyntaxKind::QualifiedNameExpression
                    | SyntaxKind::BlockCall
                    | SyntaxKind::CallExpression,
                ) => {
                    let idents: Vec<SyntaxToken> = node
                        .children_with_tokens()
                        .filter_map(NodeOrToken::into_token)
                        .filter(|t| t.kind() == SyntaxKind::Identifier)
                        .collect();
                    match (target, idents.as_slice()) {
                        (TargetSymbol::Style(want), [ns, member])
                            if ns.text() == "styles" && member.text() == want =>
                        {
                            results.push((SourceSpan::from_range(member.text_range()), false));
                        }
                        (TargetSymbol::Style(want), [_, ns, member])
                            if ns.text() == "styles" && member.text() == want =>
                        {
                            results.push((SourceSpan::from_range(member.text_range()), false));
                        }
                        (TargetSymbol::Preset(want), [ns, member])
                            if ns.text() == "presets" && member.text() == want =>
                        {
                            results.push((SourceSpan::from_range(member.text_range()), false));
                        }
                        (TargetSymbol::Preset(want), [_, ns, member])
                            if ns.text() == "presets" && member.text() == want =>
                        {
                            results.push((SourceSpan::from_range(member.text_range()), false));
                        }
                        (TargetSymbol::Numbering(want), [ns, member])
                            if ns.text() == "numbering" && member.text() == want =>
                        {
                            results.push((SourceSpan::from_range(member.text_range()), false));
                        }
                        (TargetSymbol::Numbering(want), [_, ns, member])
                            if ns.text() == "numbering" && member.text() == want =>
                        {
                            results.push((SourceSpan::from_range(member.text_range()), false));
                        }
                        (TargetSymbol::DataStore(want), [ns, member])
                            if ns.text() == "data_stores" && member.text() == want =>
                        {
                            results.push((SourceSpan::from_range(member.text_range()), false));
                        }
                        (TargetSymbol::DataStore(want), [_, ns, member])
                            if ns.text() == "data_stores" && member.text() == want =>
                        {
                            results.push((SourceSpan::from_range(member.text_range()), false));
                        }
                        (TargetSymbol::Param(want), [ns, member])
                            if ns.text() == "params" && member.text() == want =>
                        {
                            results.push((SourceSpan::from_range(member.text_range()), false));
                        }
                        (TargetSymbol::Callable(want), [single]) if single.text() == want => {
                            results.push((SourceSpan::from_range(single.text_range()), false));
                        }
                        (TargetSymbol::Callable(want), [_, member]) if member.text() == want => {
                            results.push((SourceSpan::from_range(member.text_range()), false));
                        }
                        (TargetSymbol::Let(want), [single]) if single.text() == want => {
                            results.push((SourceSpan::from_range(single.text_range()), false));
                        }
                        (TargetSymbol::Enum(want), [e, _]) if e.text() == want => {
                            results.push((SourceSpan::from_range(e.text_range()), false));
                        }
                        (TargetSymbol::ImportAlias(want), [alias, ..])
                            if idents.len() >= 2 && alias.text() == want =>
                        {
                            results.push((SourceSpan::from_range(alias.text_range()), false));
                        }
                        _ => {}
                    }
                }
                (TargetSymbol::Bookmark(want), SyntaxKind::Bookmark) => {
                    if let Some((val, span)) = Self::named_or_first_string_arg(&node, "name")
                        && val == *want
                    {
                        results.push((Self::inner_string_span(span), true));
                    }
                }
                (TargetSymbol::Bookmark(want), SyntaxKind::MathBlock | SyntaxKind::Caption) => {
                    if let Some((val, span)) = Self::named_string_arg(&node, "label")
                        && val == *want
                    {
                        results.push((Self::inner_string_span(span), true));
                    }
                }
                (TargetSymbol::Bookmark(want), SyntaxKind::FieldCall) => {
                    if matches!(
                        Self::field_call_name(&node).as_deref(),
                        Some("ref" | "page_ref")
                    ) && let Some((val, span)) = Self::named_or_first_string_arg(&node, "name")
                        && val == *want
                    {
                        results.push((Self::inner_string_span(span), false));
                    }
                }
                (TargetSymbol::Bookmark(want), SyntaxKind::Link) => {
                    if let Some((val, span)) = Self::named_string_arg(&node, "bookmark")
                        && val == *want
                    {
                        results.push((Self::inner_string_span(span), false));
                    }
                }
                (TargetSymbol::Citation(want), SyntaxKind::Cite) => {
                    for (val, span) in Self::all_string_args(&node) {
                        if val == *want {
                            results.push((Self::inner_string_span(span), false));
                        }
                    }
                }
                _ => {}
            }
        }
        results.sort_by_key(|(span, _)| (span.start(), span.end()));
        results.dedup_by_key(|(span, _)| (span.start(), span.end()));
        results
    }

    fn inner_string_span(span: SourceSpan) -> SourceSpan {
        if span.end().saturating_sub(span.start()) >= 2 {
            SourceSpan::from_range(TextRange::new(
                TextSize::from(span.start() + 1),
                TextSize::from(span.end() - 1),
            ))
        } else {
            span
        }
    }

    fn nth_ident(node: &SyntaxNode, idx: usize) -> Option<SyntaxToken> {
        node.children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| t.kind() == SyntaxKind::Identifier)
            .nth(idx)
    }

    fn last_ident(node: &SyntaxNode) -> Option<SyntaxToken> {
        node.children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| t.kind() == SyntaxKind::Identifier)
            .last()
    }

    fn classify_semantic_token(token: &SyntaxToken, index: &DocumentIndex) -> Option<u32> {
        // Indices match SEMANTIC_TOKEN_TYPES above:
        // 0=NAMESPACE 1=TYPE 2=ENUM 3=ENUM_MEMBER 4=VARIABLE 5=PARAMETER
        // 6=FUNCTION 7=MACRO 8=KEYWORD 9=PROPERTY 10=STRING 11=NUMBER
        // 12=OPERATOR 13=COMMENT 14=DECORATOR
        match token.kind() {
            SyntaxKind::LineComment => Some(13),
            SyntaxKind::PreambleFence => Some(8),
            SyntaxKind::IfKeyword
            | SyntaxKind::ElseKeyword
            | SyntaxKind::ForKeyword
            | SyntaxKind::InKeyword
            | SyntaxKind::MatchKeyword
            | SyntaxKind::NoneKeyword
            | SyntaxKind::BlocksKeyword
            | SyntaxKind::InlineKeyword => Some(8),
            SyntaxKind::StringLiteral => Some(10),
            SyntaxKind::IntegerLiteral | SyntaxKind::DecimalLiteral | SyntaxKind::LengthLiteral => {
                Some(11)
            }
            SyntaxKind::ColorLiteral => Some(3),
            SyntaxKind::HeadingMarker => Some(14),
            SyntaxKind::Dollar | SyntaxKind::DoubleDollar => Some(14),
            SyntaxKind::At => Some(7),
            SyntaxKind::Arrow
            | SyntaxKind::FatArrow
            | SyntaxKind::EqEq
            | SyntaxKind::NotEq
            | SyntaxKind::AmpAmp
            | SyntaxKind::PipePipe
            | SyntaxKind::LessEq
            | SyntaxKind::GreaterEq
            | SyntaxKind::Coalesce
            | SyntaxKind::RangeInclusive => Some(12),
            SyntaxKind::Identifier => Self::classify_identifier(token, index),
            // Intentionally leave MathContent / CodeContent / ProseText uncolored so Tree-sitter
            // injections (`latex`, `rust`, etc.) and prose highlights shine through cleanly.
            _ => None,
        }
    }

    fn classify_identifier(token: &SyntaxToken, index: &DocumentIndex) -> Option<u32> {
        let parent = token.parent()?;
        let text = token.text();
        match parent.kind() {
            SyntaxKind::DotVariantExpression => Some(3),
            SyntaxKind::NamedArgument
            | SyntaxKind::StyleProperty
            | SyntaxKind::PresetProperty
            | SyntaxKind::SettingsProperty
            | SyntaxKind::MetadataProperty
            | SyntaxKind::ThemeProperty
            | SyntaxKind::NumberingProperty
            | SyntaxKind::DataStoreProperty
            | SyntaxKind::BibliographyProperty
            | SyntaxKind::TypeField => {
                if Self::nth_ident(&parent, 0).as_ref() == Some(token) {
                    Some(9)
                } else {
                    None
                }
            }
            SyntaxKind::ParamProperty | SyntaxKind::CallableParameter => {
                if Self::nth_ident(&parent, 0).as_ref() == Some(token) {
                    Some(5)
                } else {
                    Some(1)
                }
            }
            SyntaxKind::TypeExpression => Some(1),
            SyntaxKind::Style
            | SyntaxKind::Preset
            | SyntaxKind::Numbering
            | SyntaxKind::DataStore
            | SyntaxKind::Metadata
            | SyntaxKind::Settings
            | SyntaxKind::Theme
            | SyntaxKind::Params
            | SyntaxKind::Bibliography
            | SyntaxKind::Import
            | SyntaxKind::LetDeclaration
            | SyntaxKind::EnumDeclaration
            | SyntaxKind::FunctionDeclaration
            | SyntaxKind::ComponentDeclaration => {
                if matches!(
                    text,
                    "style"
                        | "preset"
                        | "numbering"
                        | "data_store"
                        | "metadata"
                        | "settings"
                        | "theme"
                        | "params"
                        | "bibliography"
                        | "import"
                        | "as"
                        | "let"
                        | "enum"
                        | "fn"
                        | "component"
                ) {
                    Some(8)
                } else if matches!(parent.kind(), SyntaxKind::Import) {
                    Some(0)
                } else if matches!(
                    parent.kind(),
                    SyntaxKind::FunctionDeclaration | SyntaxKind::ComponentDeclaration
                ) {
                    Some(6)
                } else if matches!(parent.kind(), SyntaxKind::EnumDeclaration) {
                    Some(2)
                } else if matches!(parent.kind(), SyntaxKind::LetDeclaration) {
                    Some(4)
                } else {
                    Some(1)
                }
            }
            SyntaxKind::EnumVariant => Some(3),
            SyntaxKind::Document
            | SyntaxKind::Section
            | SyntaxKind::Header
            | SyntaxKind::Footer
            | SyntaxKind::Paragraph
            | SyntaxKind::Table
            | SyntaxKind::TableHeader
            | SyntaxKind::TableRow
            | SyntaxKind::TableCell
            | SyntaxKind::Image
            | SyntaxKind::Textbox
            | SyntaxKind::Toc
            | SyntaxKind::List
            | SyntaxKind::ListItem
            | SyntaxKind::Span
            | SyntaxKind::Bookmark
            | SyntaxKind::Comment
            | SyntaxKind::Revision
            | SyntaxKind::Note
            | SyntaxKind::Link
            | SyntaxKind::InlineSymbol
            | SyntaxKind::MathBlock
            | SyntaxKind::InlineMath
            | SyntaxKind::CodeBlock
            | SyntaxKind::ProseScope
            | SyntaxKind::Caption
            | SyntaxKind::Cite
            | SyntaxKind::BibliographyBlock
            | SyntaxKind::IncludeDirective
            | SyntaxKind::ChildrenDirective
            | SyntaxKind::BreakBlock
            | SyntaxKind::InlineBreak
            | SyntaxKind::InlineTab
            | SyntaxKind::ContentControl => Some(7),
            SyntaxKind::BlockCall | SyntaxKind::CallExpression => {
                let first = Self::nth_ident(&parent, 0);
                let second = Self::nth_ident(&parent, 1);
                if second.is_some() && first.as_ref() == Some(token) {
                    Some(0)
                } else {
                    Some(6)
                }
            }
            SyntaxKind::QualifiedNameExpression => {
                if matches!(
                    text,
                    "styles"
                        | "presets"
                        | "numbering"
                        | "data_stores"
                        | "params"
                        | "word"
                        | "theme"
                ) || index.find_import(text).is_some()
                {
                    Some(0)
                } else if index.find_enum(text).is_some() {
                    Some(2)
                } else if index.find_style(text).is_some() || index.find_preset(text).is_some() {
                    Some(1)
                } else if index.find_param(text).is_some() {
                    Some(5)
                } else {
                    Some(4)
                }
            }
            _ => None,
        }
    }

    fn push_token_specs(
        source: &SourceFile,
        token: &SyntaxToken,
        token_type: u32,
        out: &mut Vec<SemanticTokenSpec>,
    ) {
        let range = SourcePositions::range(source, SourceSpan::from_range(token.text_range()));
        if range.start.line == range.end.line {
            let len = range.end.character.saturating_sub(range.start.character);
            if len > 0 {
                out.push(SemanticTokenSpec {
                    line: range.start.line,
                    start_char: range.start.character,
                    length: len,
                    token_type,
                });
            }
            return;
        }
        // Split multiline tokens into single-line segments per LSP specification.
        for (line, (idx, part)) in (range.start.line..).zip(token.text().split('\n').enumerate()) {
            let clean = part.trim_end_matches('\r');
            let utf16_len = clean.encode_utf16().count() as u32;
            let start_char = if idx == 0 { range.start.character } else { 0 };
            if utf16_len > 0 {
                out.push(SemanticTokenSpec {
                    line,
                    start_char,
                    length: utf16_len,
                    token_type,
                });
            }
        }
    }
}
