use std::fs;
use std::path::Path;

use lsp_types::{CompletionItem, CompletionItemKind, Documentation, MarkupContent, MarkupKind};
use rowan::{TextSize, TokenAtOffset};

use crate::bib::BibFormatter;
use crate::syntax::{Parse, SyntaxKind, SyntaxNode};

use super::index::{DocumentIndex, WorkspaceContext};

pub(super) struct CompletionEngine;

impl CompletionEngine {
    pub(super) fn complete(
        source: &str,
        byte_offset: u32,
        parse: &Parse,
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
    ) -> Vec<CompletionItem> {
        let clamped = (byte_offset as usize).min(source.len());
        let prefix = Self::safe_prefix(source, clamped);

        // 1. Member access after `<qualifier>.` (e.g. `styles.`, `heu.`, `heu.styles.`, `presets.`, `numbering.`, `params.`, `word.`, `sdt.`, `theme.`, `<Enum>.`)
        if let Some(qualifier) = Self::member_access_qualifier(prefix) {
            let items = Self::complete_member_access(&qualifier, index, workspace);
            if !items.is_empty() {
                return items;
            }
        }

        // 2. String literal completions for module paths, bookmarks, and list ids
        if let Some(items) = Self::complete_string_reference(prefix, index, workspace) {
            return items;
        }

        // 3. Dot-variant completion (e.g. `format: .`, `alignment: .`, `clear: .`)
        if Self::is_dot_variant_position(prefix) {
            let context_key = Self::enclosing_property_key(prefix);
            return Self::complete_dot_variants(context_key.as_deref(), index);
        }

        // 4. Directive / inline interpolation after `@`
        if Self::is_at_directive_position(prefix) {
            return Self::complete_at_directives(index, workspace);
        }

        // 5. Preamble keyword or block property completion
        if let Some(enclosing_node) = Self::node_at_offset(&parse.syntax(), clamped as u32)
            && Self::is_inside_preamble(&enclosing_node)
        {
            return Self::complete_preamble(&enclosing_node, index, workspace);
        }

        // 6. General fallback: user symbols + imported aliases
        Self::complete_general(index, workspace)
    }

    fn safe_prefix(source: &str, mut byte_offset: usize) -> &str {
        byte_offset = byte_offset.min(source.len());
        while byte_offset > 0 && !source.is_char_boundary(byte_offset) {
            byte_offset -= 1;
        }
        &source[..byte_offset]
    }

    fn member_access_qualifier(prefix: &str) -> Option<String> {
        let trimmed_ident_end =
            prefix.trim_end_matches(|ch: char| ch.is_ascii_alphanumeric() || ch == '_');
        let before_dot = trimmed_ident_end.strip_suffix('.')?;
        let mut start = before_dot.len();
        for (idx, ch) in before_dot.char_indices().rev() {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' {
                start = idx;
            } else {
                break;
            }
        }
        let qualifier = &before_dot[start..];
        if qualifier.is_empty() {
            None
        } else {
            Some(qualifier.to_owned())
        }
    }

    fn complete_member_access(
        qualifier: &str,
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
    ) -> Vec<CompletionItem> {
        let effective_params = if index.params.is_empty() {
            workspace
                .inherited_parent
                .as_deref()
                .map_or(&index.params, |parent| &parent.index.params)
        } else {
            &index.params
        };
        match qualifier {
            "styles" => index
                .styles
                .iter()
                .map(|entry| {
                    Self::item(
                        &entry.name,
                        CompletionItemKind::STRUCT,
                        &entry.detail,
                        Some(&entry.documentation),
                    )
                })
                .collect(),
            "numbering" => index
                .numberings
                .iter()
                .map(|entry| {
                    Self::item(
                        &entry.name,
                        CompletionItemKind::INTERFACE,
                        &entry.detail,
                        Some(&entry.documentation),
                    )
                })
                .collect(),
            "presets" => index
                .presets
                .iter()
                .map(|entry| {
                    Self::item(
                        &entry.name,
                        CompletionItemKind::STRUCT,
                        &entry.detail,
                        Some(&entry.documentation),
                    )
                })
                .collect(),
            "data_stores" => index
                .data_stores
                .iter()
                .map(|entry| {
                    Self::item(
                        &entry.name,
                        CompletionItemKind::MODULE,
                        &entry.detail,
                        Some(&entry.documentation),
                    )
                })
                .collect(),
            "params" => effective_params
                .iter()
                .map(|entry| {
                    Self::item(
                        &entry.name,
                        CompletionItemKind::FIELD,
                        &entry.detail,
                        Some(&entry.documentation),
                    )
                })
                .collect(),
            "word" => vec![
                Self::item(
                    "page",
                    CompletionItemKind::FUNCTION,
                    "word.page()",
                    Some("Current page number field (`PAGE`)."),
                ),
                Self::item(
                    "pages",
                    CompletionItemKind::FUNCTION,
                    "word.pages()",
                    Some("Total page count field (`NUMPAGES`)."),
                ),
                Self::item(
                    "toc",
                    CompletionItemKind::FUNCTION,
                    "word.toc(levels: 1..=3, include_page_numbers: true, hyperlinks: true)",
                    Some("Table of contents field (`TOC`)."),
                ),
                Self::item(
                    "tof",
                    CompletionItemKind::FUNCTION,
                    "word.tof()",
                    Some("Table of Figures field (`TOC \\c \"Figure\" \\h \\z`)."),
                ),
                Self::item(
                    "tot",
                    CompletionItemKind::FUNCTION,
                    "word.tot()",
                    Some("Table of Tables field (`TOC \\c \"Table\" \\h \\z`)."),
                ),
                Self::item(
                    "list_of",
                    CompletionItemKind::FUNCTION,
                    "word.list_of(\"Listing\")",
                    Some(
                        "List of captions for a custom SEQ identifier (`TOC \\c \"<seq>\" \\h \\z`).",
                    ),
                ),
                Self::item(
                    "seq",
                    CompletionItemKind::FUNCTION,
                    "word.seq(\"Figure\", format: .arabic)",
                    Some("Native Word sequence number field (`SEQ`)."),
                ),
                Self::item(
                    "ref",
                    CompletionItemKind::FUNCTION,
                    "word.ref(bookmark, mode: .text | .number | .number_no_context | .number_full, suppress_non_delimiters: false, hyperlink: true)",
                    Some(
                        "Cross-reference to a bookmark (`REF`, with optional `\\r`/`\\n`/`\\w`/`\\t`/`\\h` switches).",
                    ),
                ),
                Self::item(
                    "page_ref",
                    CompletionItemKind::FUNCTION,
                    "word.page_ref(bookmark, hyperlink: true)",
                    Some("Page number reference to a bookmark (`PAGEREF`)."),
                ),
                Self::item(
                    "style_ref",
                    CompletionItemKind::FUNCTION,
                    "word.style_ref(word.styles.heading1, number: false)",
                    Some("Running header/footer style reference field (`STYLEREF`)."),
                ),
                Self::item(
                    "styles",
                    CompletionItemKind::MODULE,
                    "word.styles.*",
                    Some(
                        "Built-in Word paragraph styles (`normal`, `heading1`..`heading9`, `toc1`..`toc9`).",
                    ),
                ),
            ],
            "word.styles" => [
                ("normal", "Built-in Normal paragraph style"),
                ("heading1", "Built-in Heading 1 paragraph style"),
                ("heading2", "Built-in Heading 2 paragraph style"),
                ("heading3", "Built-in Heading 3 paragraph style"),
                ("heading4", "Built-in Heading 4 paragraph style"),
                ("heading5", "Built-in Heading 5 paragraph style"),
                ("heading6", "Built-in Heading 6 paragraph style"),
                ("heading7", "Built-in Heading 7 paragraph style"),
                ("heading8", "Built-in Heading 8 paragraph style"),
                ("heading9", "Built-in Heading 9 paragraph style"),
                ("toc1", "Built-in TOC 1 paragraph style"),
                ("toc2", "Built-in TOC 2 paragraph style"),
                ("toc3", "Built-in TOC 3 paragraph style"),
                ("toc4", "Built-in TOC 4 paragraph style"),
                ("toc5", "Built-in TOC 5 paragraph style"),
                ("toc6", "Built-in TOC 6 paragraph style"),
                ("toc7", "Built-in TOC 7 paragraph style"),
                ("toc8", "Built-in TOC 8 paragraph style"),
                ("toc9", "Built-in TOC 9 paragraph style"),
            ]
            .into_iter()
            .map(|(name, desc)| {
                let doc = index
                    .find_builtin_style(name)
                    .map_or_else(|| desc.to_owned(), |entry| entry.documentation.clone());
                Self::item(name, CompletionItemKind::STRUCT, desc, Some(&doc))
            })
            .collect(),
            "sdt" => [
                ("rich_text", "Rich text content control"),
                ("plain_text", "Plain text content control"),
                ("date", "Date picker content control"),
                ("dropdown", "Drop-down list content control"),
                ("combo_box", "Combo box content control"),
                ("checkbox", "Checkbox content control"),
                ("picture", "Picture content control"),
                ("repeating_section", "Repeating section content control"),
                (
                    "repeating_section_item",
                    "Repeating section item content control",
                ),
                ("bibliography", "Bibliography content control"),
                ("citation", "Citation content control"),
                ("doc_part", "Building block gallery content control"),
                ("group", "Group content control"),
            ]
            .into_iter()
            .map(|(name, desc)| Self::item(name, CompletionItemKind::KEYWORD, desc, Some(desc)))
            .collect(),
            "theme" => vec![
                Self::item(
                    "primary",
                    CompletionItemKind::PROPERTY,
                    "Theme primary color",
                    None,
                ),
                Self::item(
                    "accent",
                    CompletionItemKind::PROPERTY,
                    "Theme accent color",
                    None,
                ),
                Self::item(
                    "text",
                    CompletionItemKind::PROPERTY,
                    "Theme text color",
                    None,
                ),
                Self::item(
                    "muted",
                    CompletionItemKind::PROPERTY,
                    "Theme muted color",
                    None,
                ),
                Self::item(
                    "fonts",
                    CompletionItemKind::MODULE,
                    "Theme font family group",
                    None,
                ),
            ],
            "theme.fonts" => vec![
                Self::item(
                    "major",
                    CompletionItemKind::PROPERTY,
                    "Heading font family",
                    None,
                ),
                Self::item(
                    "minor",
                    CompletionItemKind::PROPERTY,
                    "Body font family",
                    None,
                ),
            ],
            other => {
                if let Some(ext) = workspace.resolve_import(other) {
                    return Self::complete_module_root(other, &ext.relative_path, &ext.index);
                }
                if let Some((alias, rest)) = other.split_once('.')
                    && let Some(ext) = workspace.resolve_import(alias)
                {
                    return Self::complete_module_subnamespace(
                        alias,
                        rest,
                        &ext.relative_path,
                        &ext.index,
                    );
                }
                if let Some(decl) = index.find_enum(other) {
                    decl.variants
                        .iter()
                        .map(|(variant, _)| {
                            Self::item(
                                variant,
                                CompletionItemKind::ENUM_MEMBER,
                                &format!("{other}.{variant}"),
                                None,
                            )
                        })
                        .collect()
                } else {
                    Vec::new()
                }
            }
        }
    }

    fn complete_module_root(
        alias: &str,
        rel_path: &str,
        index: &DocumentIndex,
    ) -> Vec<CompletionItem> {
        let mut items = Vec::new();
        if !index.styles.is_empty() {
            items.push(Self::item(
                "styles",
                CompletionItemKind::MODULE,
                &format!("{alias}.styles.* ({rel_path})"),
                Some(&format!("Styles exported by `{rel_path}`.")),
            ));
        }
        if !index.numberings.is_empty() {
            items.push(Self::item(
                "numbering",
                CompletionItemKind::MODULE,
                &format!("{alias}.numbering.* ({rel_path})"),
                Some(&format!("Numbering definitions exported by `{rel_path}`.")),
            ));
        }
        if !index.data_stores.is_empty() {
            items.push(Self::item(
                "data_stores",
                CompletionItemKind::MODULE,
                &format!("{alias}.data_stores.* ({rel_path})"),
                Some(&format!("Data stores exported by `{rel_path}`.")),
            ));
        }
        if !index.presets.is_empty() {
            items.push(Self::item(
                "presets",
                CompletionItemKind::MODULE,
                &format!("{alias}.presets.* ({rel_path})"),
                Some(&format!("Page/doc_grid presets exported by `{rel_path}`.")),
            ));
        }
        for entry in &index.presets {
            items.push(Self::item(
                &entry.name,
                CompletionItemKind::STRUCT,
                &format!("{} ({rel_path})", entry.detail),
                Some(&entry.documentation),
            ));
        }
        for entry in &index.components {
            items.push(Self::item(
                &entry.name,
                CompletionItemKind::FUNCTION,
                &format!("{} ({rel_path})", entry.detail),
                Some(&entry.documentation),
            ));
        }
        for entry in &index.functions {
            items.push(Self::item(
                &entry.name,
                CompletionItemKind::FUNCTION,
                &format!("{} ({rel_path})", entry.detail),
                Some(&entry.documentation),
            ));
        }
        for entry in &index.lets {
            items.push(Self::item(
                &entry.name,
                CompletionItemKind::CONSTANT,
                &format!("{} ({rel_path})", entry.detail),
                Some(&entry.documentation),
            ));
        }
        for decl in &index.enums {
            items.push(Self::item(
                &decl.name,
                CompletionItemKind::ENUM,
                &format!("enum ({rel_path})"),
                None,
            ));
        }
        items
    }

    fn complete_module_subnamespace(
        alias: &str,
        sub: &str,
        rel_path: &str,
        index: &DocumentIndex,
    ) -> Vec<CompletionItem> {
        match sub {
            "styles" => index
                .styles
                .iter()
                .map(|entry| {
                    Self::item(
                        &entry.name,
                        CompletionItemKind::STRUCT,
                        &format!("{} ({rel_path})", entry.detail),
                        Some(&entry.documentation),
                    )
                })
                .collect(),
            "numbering" => index
                .numberings
                .iter()
                .map(|entry| {
                    Self::item(
                        &entry.name,
                        CompletionItemKind::INTERFACE,
                        &format!("{} ({rel_path})", entry.detail),
                        Some(&entry.documentation),
                    )
                })
                .collect(),
            "data_stores" => index
                .data_stores
                .iter()
                .map(|entry| {
                    Self::item(
                        &entry.name,
                        CompletionItemKind::MODULE,
                        &format!("{} ({rel_path})", entry.detail),
                        Some(&entry.documentation),
                    )
                })
                .collect(),
            "presets" => index
                .presets
                .iter()
                .map(|entry| {
                    Self::item(
                        &entry.name,
                        CompletionItemKind::STRUCT,
                        &format!("{} ({rel_path})", entry.detail),
                        Some(&entry.documentation),
                    )
                })
                .collect(),
            enum_name => {
                if let Some(decl) = index.find_enum(enum_name) {
                    decl.variants
                        .iter()
                        .map(|(variant, _)| {
                            Self::item(
                                variant,
                                CompletionItemKind::ENUM_MEMBER,
                                &format!("{alias}.{enum_name}.{variant}"),
                                None,
                            )
                        })
                        .collect()
                } else {
                    Vec::new()
                }
            }
        }
    }

    fn complete_string_reference(
        prefix: &str,
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
    ) -> Option<Vec<CompletionItem>> {
        let last_quote = prefix.rfind('"')?;
        let before_quote = prefix[..last_quote].trim_end();
        // Ensure we are inside an unclosed string on the current line.
        let line_start = prefix.rfind('\n').map_or(0, |pos| pos + 1);
        let quote_count = prefix[line_start..].chars().filter(|&ch| ch == '"').count();
        if quote_count % 2 == 0 {
            return None;
        }
        if Self::is_module_path_prefix(before_quote) {
            return Some(Self::complete_wdsl_paths(workspace));
        }
        if Self::is_bib_path_prefix(before_quote) {
            return Some(Self::complete_bib_paths(workspace));
        }
        if Self::is_cite_string_prefix(before_quote) {
            return Some(
                workspace
                    .bib_entries
                    .values()
                    .map(|item| {
                        let year = item.entry.year_text().unwrap_or_default();
                        let author = item.entry.short_author_citation();
                        let detail = if year.is_empty() {
                            format!("{author} — {}", item.entry.title)
                        } else {
                            format!("{author} ({year}) — {}", item.entry.title)
                        };
                        Self::item(
                            &item.entry.key,
                            CompletionItemKind::REFERENCE,
                            &detail,
                            Some(&BibFormatter::format_hover_summary(&item.entry)),
                        )
                    })
                    .collect(),
            );
        }
        if before_quote.ends_with("bookmark:")
            || before_quote.ends_with("word.ref(")
            || before_quote.ends_with("word.page_ref(")
        {
            let mut items: Vec<CompletionItem> = index
                .bookmarks
                .iter()
                .map(|entry| {
                    Self::item(
                        &entry.name,
                        CompletionItemKind::VALUE,
                        "declared bookmark",
                        Some(&entry.documentation),
                    )
                })
                .collect();
            for module in &workspace.includes {
                for entry in &module.index.bookmarks {
                    items.push(Self::item(
                        &entry.name,
                        CompletionItemKind::VALUE,
                        &format!("bookmark ({})", module.relative_path),
                        Some(&entry.documentation),
                    ));
                }
            }
            if let Some(parent) = &workspace.inherited_parent {
                for entry in &parent.index.bookmarks {
                    items.push(Self::item(
                        &entry.name,
                        CompletionItemKind::VALUE,
                        &format!("bookmark ({})", parent.relative_path),
                        Some(&entry.documentation),
                    ));
                }
            }
            return Some(items);
        }
        if before_quote.ends_with("continue_from:") {
            let mut items: Vec<CompletionItem> = index
                .list_ids
                .iter()
                .map(|entry| {
                    Self::item(
                        &entry.name,
                        CompletionItemKind::VALUE,
                        "declared list id",
                        Some(&entry.documentation),
                    )
                })
                .collect();
            for module in &workspace.includes {
                for entry in &module.index.list_ids {
                    items.push(Self::item(
                        &entry.name,
                        CompletionItemKind::VALUE,
                        &format!("list id ({})", module.relative_path),
                        Some(&entry.documentation),
                    ));
                }
            }
            return Some(items);
        }
        None
    }

    fn is_module_path_prefix(before_quote: &str) -> bool {
        let ends_with_kw = |kw: &str| {
            before_quote.strip_suffix(kw).is_some_and(|rest| {
                rest.is_empty()
                    || rest.ends_with(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            })
        };
        ends_with_kw("import") || before_quote.ends_with("@include(") || ends_with_kw("@include")
    }

    fn is_bib_path_prefix(before_quote: &str) -> bool {
        let ends_with_kw = |kw: &str| {
            before_quote.strip_suffix(kw).is_some_and(|rest| {
                rest.is_empty()
                    || rest.ends_with(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            })
        };
        if ends_with_kw("bibliography") || before_quote.ends_with("source:") {
            return true;
        }
        // Handle `sources: ["a.bib", "` by scanning back to an unmatched `[` preceded by `sources:`.
        let mut depth = 0_i32;
        for (idx, ch) in before_quote.char_indices().rev() {
            match ch {
                ']' => depth += 1,
                '[' => {
                    if depth == 0 {
                        return before_quote[..idx].trim_end().ends_with("sources:");
                    }
                    depth -= 1;
                }
                '\n' => break,
                _ => {}
            }
        }
        false
    }

    fn is_cite_string_prefix(before_quote: &str) -> bool {
        // Walk backwards to nearest unmatched `(` on this line/slice and check if preceded by `@cite`.
        let mut depth = 0_i32;
        for (idx, ch) in before_quote.char_indices().rev() {
            match ch {
                ')' => depth += 1,
                '(' => {
                    if depth == 0 {
                        let before_paren = before_quote[..idx].trim_end();
                        if before_paren.ends_with("@cite") {
                            // Make sure we are not typing a named arg value like `locator: "`
                            let inside = before_quote[idx + 1..].trim_end();
                            if inside.ends_with(':') {
                                return false;
                            }
                            return true;
                        }
                        return false;
                    }
                    depth -= 1;
                }
                '\n' => break,
                _ => {}
            }
        }
        false
    }

    fn complete_bib_paths(workspace: &WorkspaceContext) -> Vec<CompletionItem> {
        let Some(base_dir) = workspace.base_dir.as_deref() else {
            return Vec::new();
        };
        let mut paths = Vec::new();
        Self::collect_files_with_extensions(base_dir, base_dir, 0, &["bib", "json"], &mut paths);
        paths.sort();
        paths
            .into_iter()
            .map(|rel| {
                Self::item(
                    &rel,
                    CompletionItemKind::FILE,
                    "Bibliography file",
                    Some(&format!("Relative bibliography file `{rel}`")),
                )
            })
            .collect()
    }

    fn collect_files_with_extensions(
        root: &Path,
        dir: &Path,
        depth: usize,
        exts: &[&str],
        out: &mut Vec<String>,
    ) {
        if depth > 2 {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') || name == "target" {
                continue;
            }
            if path.is_dir() {
                Self::collect_files_with_extensions(root, &path, depth + 1, exts, out);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| exts.contains(&ext))
                && let Ok(rel) = path.strip_prefix(root)
            {
                let posix = rel
                    .components()
                    .filter_map(|c| match c {
                        std::path::Component::Normal(s) => s.to_str(),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("/");
                if !posix.is_empty() {
                    out.push(posix);
                }
            }
        }
    }

    fn complete_wdsl_paths(workspace: &WorkspaceContext) -> Vec<CompletionItem> {
        let Some(base_dir) = workspace.base_dir.as_deref() else {
            return Vec::new();
        };
        let mut paths = Vec::new();
        Self::collect_wdsl_files(base_dir, base_dir, 0, &mut paths);
        paths.sort();
        paths
            .into_iter()
            .filter(|rel| workspace.current_file_name.as_deref() != Some(rel.as_str()))
            .map(|rel| {
                Self::item(
                    &rel,
                    CompletionItemKind::FILE,
                    "Word DSL module",
                    Some(&format!("Relative module path `{rel}`")),
                )
            })
            .collect()
    }

    fn collect_wdsl_files(root: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) {
        if depth > 2 {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') || name == "target" {
                continue;
            }
            if path.is_dir() {
                Self::collect_wdsl_files(root, &path, depth + 1, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("wdsl")
                && let Ok(rel) = path.strip_prefix(root)
            {
                let posix = rel
                    .components()
                    .filter_map(|c| match c {
                        std::path::Component::Normal(s) => s.to_str(),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("/");
                if !posix.is_empty() {
                    out.push(posix);
                }
            }
        }
    }

    fn is_dot_variant_position(prefix: &str) -> bool {
        let trimmed = prefix.trim_end_matches(|ch: char| ch.is_ascii_alphanumeric() || ch == '_');
        let Some(before_dot) = trimmed.strip_suffix('.') else {
            return false;
        };
        match before_dot.chars().next_back() {
            None => true,
            Some(ch) => !ch.is_ascii_alphanumeric() && ch != '_' && ch != '.' && ch != ')',
        }
    }

    fn enclosing_property_key(prefix: &str) -> Option<String> {
        let trimmed = prefix.trim_end_matches(|ch: char| ch.is_ascii_alphanumeric() || ch == '_');
        let before_dot = trimmed.strip_suffix('.')?.trim_end();
        if let Some(before_paren) = before_dot.strip_suffix('(') {
            let trimmed_call = before_paren.trim_end();
            if trimmed_call.ends_with("@caption") {
                return Some("@caption".to_owned());
            }
            if trimmed_call.ends_with("@prose") {
                return Some("prose_style".to_owned());
            }
        }
        let before_colon = before_dot.strip_suffix(':')?.trim_end();
        let mut start = before_colon.len();
        for (idx, ch) in before_colon.char_indices().rev() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                start = idx;
            } else {
                break;
            }
        }
        let key = &before_colon[start..];
        if key.is_empty() {
            None
        } else {
            Some(key.to_owned())
        }
    }

    fn complete_dot_variants(
        property_key: Option<&str>,
        index: &DocumentIndex,
    ) -> Vec<CompletionItem> {
        let builtin: &[&str] = match property_key {
            Some("@caption") => &["figure", "table", "equation"],
            Some("format") => &[
                "arabic",
                "decimal",
                "lower_letter",
                "upper_letter",
                "lower_roman",
                "upper_roman",
                "bullet",
                "decimal_zero",
                "chinese_counting",
                "chinese_counting_thousand",
                "chinese_legal_simplified",
                "ideograph_traditional",
                "ideograph_zodiac",
                "none",
            ],
            Some("alignment" | "align") => &[
                "left",
                "center",
                "center_group",
                "right",
                "justified",
                "distributed",
            ],
            Some("default_alignment") => &["center_group", "center", "left", "right"],
            Some("break_binary") => &["before", "after", "repeat"],
            Some("break_binary_sub") => &["minus_minus", "minus_plus", "plus_minus"],
            Some("integral_limits" | "nary_limits") => &["sub_sup", "under_over"],
            Some("break_type") => &["next_page", "continuous", "even_page", "odd_page"],
            Some("suffix") => &["tab", "space", "nothing"],
            Some("kind") => &[
                "figure",
                "table",
                "equation",
                "unordered",
                "ordered",
                "default",
                "first",
                "even",
                "continuous",
                "next_page",
                "even_page",
                "odd_page",
                "none",
            ],
            Some("style") => &["gb_t_7714", "ieee", "apa", "mla", "chicago"],
            Some("sort") => &["citation_order", "author_year", "source_order"],
            Some("mode") => &[
                "superscript",
                "inline",
                "narrative",
                "text",
                "number",
                "number_no_context",
                "number_full",
            ],
            Some("numbering") => &["static", "native_list"],
            Some("prose_style") => &["none"],
            Some("number") => &["auto"],
            Some("size") => &["a4", "letter", "legal", "a3", "a5"],
            Some("orientation") => &["portrait", "landscape"],
            Some("clear") => &["none", "left", "right", "all"],
            Some("layout") => &["fixed", "autofit"],
            Some("wrap") => &[
                "inline",
                "square",
                "tight",
                "through",
                "top_and_bottom",
                "behind",
                "in_front",
            ],
            Some("vertical_align" | "vertical_alignment") => &["top", "center", "bottom"],
            Some("restart") => &["continuous", "page", "section"],
            Some("punctuation_compression") => &["none", "compress", "compress_and_kana"],
            Some("type") => &["default", "lines", "lines_and_chars", "snap_to_chars"],
            Some("text_direction") => &[
                "horizontal",
                "vertical_rotated",
                "vertical",
                "bottom_to_top",
                "horizontal_rotated",
                "vertical_left_to_right_rotated",
            ],
            Some("fill" | "border") => &["none"],
            Some("theme") => &["light", "mono", "dark"],
            _ => &[],
        };

        let mut items: Vec<CompletionItem> = builtin
            .iter()
            .map(|variant| {
                Self::item(
                    variant,
                    CompletionItemKind::ENUM_MEMBER,
                    &format!(".{variant}"),
                    None,
                )
            })
            .collect();

        if items.is_empty() {
            for decl in &index.enums {
                for (variant, _) in &decl.variants {
                    items.push(Self::item(
                        variant,
                        CompletionItemKind::ENUM_MEMBER,
                        &format!("{}.{}", decl.name, variant),
                        None,
                    ));
                }
            }
        }
        items
    }

    fn is_at_directive_position(prefix: &str) -> bool {
        let trimmed = prefix
            .trim_end_matches(|ch: char| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.');
        trimmed.ends_with('@')
    }

    fn complete_at_directives(
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
    ) -> Vec<CompletionItem> {
        let mut items: Vec<CompletionItem> = [
            ("document", "Explicit document root block (`@document { ... }`)"),
            ("section", "Page-setup section (`@section(page: ..., prose_style: styles.body_cn, doc_grid: ..., break_type: .odd_page, page_numbering: ...) { ... }`)"),
            ("prose", "Lexical default prose paragraph style scope (`@prose(styles.quote_cn) { ... }` or `@prose(.none) { ... }`)"),
            ("include", "Include external chapter or partial (`@include(\"chapters/ch1.wdsl\")` or `@include \"chapters/ch1.wdsl\"`)"),
            ("children", "Expand caller's `{ ... }` children inside a `blocks` component (`@children`)"),
            ("header", "Section header region (`@header(kind: .default) { ... }`; empty `{}` clears inheritance)"),
            ("footer", "Section footer region (`@footer(kind: .default) { ... }`; empty `{}` clears inheritance)"),
            ("p", "Explicit styled paragraph (`@p(style: styles.body)[...]`)"),
            ("heading", "Explicit heading (`@heading(1)[...]`)"),
            ("list", "Explicit list (`@list(kind: .ordered, numbering: numbering.legal) { ... }`)"),
            ("item", "Explicit list item (`@item[...]` or `@item { ... }`)"),
            ("table", "Table block (`@table(style: styles.three_line, columns: [3cm, 5cm]) { ... }`)"),
            ("thead", "Repeating table header row (`@thead { ... }`)"),
            ("row", "Table row (`@row { ... }`)"),
            ("cell", "Table cell (`@cell[...]` or `@cell { ... }`)"),
            ("image", "Block or inline raster image (`@image(source: \"...\", size: { width: 8cm }, alt: \"...\")`)"),
            ("textbox", "Positioned textbox (`@textbox(width: ..., height: ..., text_direction: .vertical_rotated, fill: #FFFFFF, border: { width: 0.75pt, color: #000000 }) { ... }`)"),
            ("math", "Native OMML math equation (`@math[a^2 + b^2 = c^2]` or `@math(number: .auto, label: \"eq_1\") { ... }`; shorthand `$...$` / `$$...$$`)"),
            ("code", "Syntax-highlighted code block (`@code(lang: \"rust\", line_numbers: true, theme: .light, title: \"...\") { ... }`)"),
            ("caption", "Auto-numbered figure/table/equation caption using native Word `SEQ` field (`@caption(.figure, label: \"fig_1\")[Title]`)"),
            ("cite", "Citation reference (`@cite(\"knuth1984\", \"doe2024\")`; supports `mode: .superscript | .inline | .narrative`)"),
            ("bibliography", "Formatted bibliography section (`@bibliography(style: .gb_t_7714)`)"),
            ("page_break", "Explicit page break (`@page_break`)"),
            ("column_break", "Explicit column break (`@column_break`)"),
            ("br", "Inline line break (`@br` or `@br(clear: .all)`)"),
            ("tab", "Inline tab stop (`@tab`)"),
            ("symbol", "Inline symbol glyph (`@symbol(font: \"Wingdings 2\", char: \"F052\")`)"),
            ("link", "External or bookmark hyperlink (`@link(url: \"...\")[...]` / `@link(bookmark: \"...\")[...]`)"),
            ("span", "Inline character style or direct formatting span (`@span(style: styles.code, fit_width: 48pt)[...]`)"),
            ("bookmark", "Named bookmark (`@bookmark(\"id\")[...]`)"),
            ("comment", "Word review comment (`@comment(author: \"...\")[...]{ ... }`)"),
            ("ins", "Tracked insertion (`@ins(author: \"...\")[...]`)"),
            ("del", "Tracked deletion (`@del(author: \"...\")[...]`)"),
            ("footnote", "Footnote (`@footnote { ... }`)"),
            ("endnote", "Endnote (`@endnote { ... }`)"),
            ("word.page", "Current page number field (`@word.page()`)"),
            ("word.pages", "Total page count field (`@word.pages()`)"),
            ("word.toc", "Table of contents block (`@word.toc(levels: 1..=3, include_page_numbers: true, hyperlinks: true)`)"),
            ("word.tof", "Table of figures block (`@word.tof()`)"),
            ("word.tot", "Table of tables block (`@word.tot()`)"),
            ("word.list_of", "Custom SEQ caption table (`@word.list_of(\"Listing\")`)"),
            ("word.seq", "Inline Word SEQ sequence field (`@word.seq(\"Figure\")`)"),
            ("word.ref", "Bookmark cross-reference (`@word.ref(\"id\")`)"),
            ("word.page_ref", "Bookmark page reference (`@word.page_ref(\"id\")`)"),
            ("word.style_ref", "Running style reference field (`@word.style_ref(word.styles.heading1)`)"),
            ("sdt.rich_text", "Rich text content control"),
            ("sdt.plain_text", "Plain text content control"),
            ("sdt.date", "Date picker content control"),
            ("sdt.dropdown", "Drop-down list content control"),
            ("sdt.checkbox", "Checkbox content control"),
            ("if", "Conditional markup block (`@if cond { ... } @else { ... }`)"),
            ("else", "Conditional fallback branch (`@else { ... }`)"),
            ("for", "Finite iteration block (`@for item in items { ... }`)"),
            ("match", "Exhaustive match block (`@match value { ... }`)"),
        ]
        .into_iter()
        .map(|(name, desc)| Self::item(name, CompletionItemKind::KEYWORD, desc, Some(desc)))
        .collect();

        for comp in &index.components {
            items.push(Self::item(
                &comp.name,
                CompletionItemKind::FUNCTION,
                &comp.detail,
                Some(&comp.documentation),
            ));
        }
        for func in &index.functions {
            items.push(Self::item(
                &func.name,
                CompletionItemKind::FUNCTION,
                &func.detail,
                Some(&func.documentation),
            ));
        }
        for binding in &index.lets {
            items.push(Self::item(
                &binding.name,
                CompletionItemKind::CONSTANT,
                &binding.detail,
                Some(&binding.documentation),
            ));
        }
        for (alias, ext) in &workspace.imports {
            items.push(Self::item(
                alias,
                CompletionItemKind::MODULE,
                &format!("imported module `{}`", ext.relative_path),
                Some(&format!(
                    "Imported namespace `{alias}` from `{}`.",
                    ext.relative_path
                )),
            ));
        }
        items
    }

    fn complete_preamble(
        node: &SyntaxNode,
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
    ) -> Vec<CompletionItem> {
        let container_kind = node.ancestors().find_map(|ancestor| {
            matches!(
                ancestor.kind(),
                SyntaxKind::Metadata
                    | SyntaxKind::Settings
                    | SyntaxKind::Theme
                    | SyntaxKind::Style
                    | SyntaxKind::Preset
                    | SyntaxKind::Bibliography
                    | SyntaxKind::Numbering
                    | SyntaxKind::DataStore
            )
            .then_some(ancestor.kind())
        });

        match container_kind {
            Some(SyntaxKind::Preset) => Self::property_items(&[
                (
                    "size",
                    "Page size (`.a4`, `.letter`, or `{ width, height }`)",
                ),
                (
                    "orientation",
                    "Page orientation (`.portrait` or `.landscape`)",
                ),
                (
                    "margin",
                    "Page margins (uniform length or `{ top, bottom, left, right }`)",
                ),
                ("header_distance", "Distance from top edge to header"),
                ("footer_distance", "Distance from bottom edge to footer"),
                ("gutter", "Binding gutter margin"),
                (
                    "mirror_margins",
                    "Mirror inside/outside margins (`true` / `false`)",
                ),
                (
                    "type",
                    "Document grid type (`.default`, `.lines`, `.lines_and_chars`, `.snap_to_chars`)",
                ),
                ("line_pitch", "Document grid line pitch (e.g. `15.6pt`)"),
                ("char_space", "Document grid character pitch"),
            ]),
            Some(SyntaxKind::Bibliography) => Self::property_items(&[
                ("source", "Single `.bib` or CSL-JSON bibliography file path"),
                (
                    "sources",
                    "List of `.bib` / CSL-JSON bibliography file paths",
                ),
                (
                    "style",
                    "Citation & bibliography style (`.gb_t_7714`, `.ieee`, `.apa`, `.mla`, `.chicago`)",
                ),
                (
                    "sort",
                    "Bibliography sort order (`.citation_order`, `.author_year`, `.source_order`)",
                ),
                (
                    "superscript",
                    "Render numeric citations as superscript (`true` / `false`)",
                ),
                (
                    "compress",
                    "Merge consecutive numeric citations like `[1-3]` (`true` / `false`)",
                ),
                (
                    "links",
                    "Link inline citations to bibliography entries (`true` / `false`)",
                ),
                (
                    "numbering",
                    "Bibliography numbering strategy (`.static` paragraphs + hyperlinks, or `.native_list` Word list + live `REF \\r \\h` fields)",
                ),
            ]),
            Some(SyntaxKind::Metadata) => Self::property_items(&[
                ("title", "Document title"),
                ("author", "Document author"),
                ("subject", "Document subject"),
                ("description", "Document description"),
                ("keywords", "List of document keywords"),
                (
                    "language",
                    "Document language tag (e.g. \"zh-CN\", \"en-US\")",
                ),
                ("created", "Creation timestamp (RFC 3339)"),
                ("modified", "Modification timestamp (RFC 3339)"),
            ]),
            Some(SyntaxKind::Settings) => Self::property_items(&[
                (
                    "punctuation_compression",
                    "East Asian punctuation compression (`.none`, `.compress`, `.compress_and_kana`)",
                ),
                (
                    "punctuation_kerning",
                    "Enable or disable punctuation kerning (`true` / `false`)",
                ),
                (
                    "east_asia_layout",
                    "Enable Word East Asian typography layout & compatibility mode 15 (`true` / `false`)",
                ),
                (
                    "default_tab_stop",
                    "Document default tab stop interval (e.g. `21pt`)",
                ),
                (
                    "latin_language",
                    "Default Latin BCP 47 language tag (e.g. `\"en-US\"`)",
                ),
                (
                    "east_asia_language",
                    "Default East Asian BCP 47 language tag (e.g. `\"zh-CN\"`)",
                ),
                (
                    "math",
                    "OMML math settings record (`{ font, break_binary, small_frac, integral_limits, nary_limits, ... }`)",
                ),
                (
                    "captions",
                    "Auto-numbering caption defaults (`{ figure: { ... }, table: { ... }, equation: { ... } }`)",
                ),
                (
                    "prose_style",
                    "Default paragraph style for bare Markdown prose paragraphs (`styles.body_cn` or `.none`)",
                ),
            ]),
            Some(SyntaxKind::Theme) => Self::property_items(&[
                ("primary", "Primary theme color (#RRGGBB)"),
                ("accent", "Accent theme color (#RRGGBB)"),
                ("text", "Primary body text color"),
                ("muted", "Muted secondary text color"),
                (
                    "fonts",
                    "Theme fonts record `{ major: \"...\", minor: \"...\" }`",
                ),
            ]),
            Some(SyntaxKind::Style) => {
                let is_table_style = node.ancestors().find_map(|ancestor| {
                    (ancestor.kind() == SyntaxKind::Style).then(|| {
                        ancestor
                            .children_with_tokens()
                            .filter_map(rowan::NodeOrToken::into_token)
                            .any(|tok| {
                                tok.kind() == SyntaxKind::Identifier && tok.text() == "table"
                            })
                    })
                }) == Some(true);
                if is_table_style {
                    Self::property_items(&[
                        ("layout", "Table layout algorithm (`.fixed` or `.autofit`)"),
                        (
                            "width",
                            "Preferred table width (`.auto`, length, or percentage)",
                        ),
                        (
                            "alignment",
                            "Table horizontal alignment (`.start`, `.center`, or `.end`)",
                        ),
                        ("indent", "Table leading indent length"),
                        ("direction", "Table bidi direction (`.ltr` or `.rtl`)"),
                        ("cell_spacing", "Spacing between cells"),
                        (
                            "cell_margins",
                            "Default cell padding (`{ top, right, bottom, left }`)",
                        ),
                        (
                            "borders",
                            "Table borders (`{ top, bottom, left, right, inside_horizontal, inside_vertical }`)",
                        ),
                        ("shading", "Default table shading (`{ fill: #RRGGBB }`)"),
                        (
                            "header",
                            "Header row defaults (`{ height, allow_split, borders, shading, margins, vertical_alignment, paragraph_style }`)",
                        ),
                        (
                            "row",
                            "Body row defaults (`{ height, allow_split, borders, shading, margins, vertical_alignment, paragraph_style }`)",
                        ),
                        (
                            "zebra",
                            "Alternating body-row shading (`{ fill: #F7F9FC }` or `{ odd: {...}, even: {...} }`)",
                        ),
                    ])
                } else {
                    Self::property_items(&[
                        ("based_on", "Base style reference (`styles.<name>`)"),
                        (
                            "font",
                            "Font properties record (`{ family, size, bold, italic, ... }`)",
                        ),
                        ("color", "Text color (`#RRGGBB` or `theme.primary`)"),
                        (
                            "alignment",
                            "Paragraph alignment (`.left`, `.center`, `.right`, `.justified`, `.distributed`)",
                        ),
                        ("direction", "Paragraph bidi direction (`.ltr` / `.rtl`)"),
                        ("text_direction", "Vertical / horizontal text direction"),
                        ("outline_level", "Heading outline level (0..=8)"),
                        (
                            "indentation",
                            "Paragraph indentation record (`{ left, right, first_line, hanging }`)",
                        ),
                        (
                            "spacing",
                            "Paragraph spacing record (`{ before, before_lines, after, after_lines, line }`)",
                        ),
                        (
                            "keep_with_next",
                            "Keep paragraph with next paragraph (`true` / `false`)",
                        ),
                        (
                            "keep_together",
                            "Keep lines of paragraph together (`true` / `false`)",
                        ),
                        ("widow_control", "Widow/orphan control (`true` / `false`)"),
                        (
                            "page_break_before",
                            "Start paragraph on a new page (`true` / `false`)",
                        ),
                        ("snap_to_grid", "Snap paragraph to document grid"),
                        ("line_numbering", "Include or suppress line numbering"),
                        ("hyphenation", "Allow or suppress automatic hyphenation"),
                        (
                            "contextual_spacing",
                            "Ignore spacing between identical styles",
                        ),
                        ("borders", "Paragraph border configuration"),
                        ("shading", "Paragraph or run background shading"),
                        ("tabs", "Custom tab stop definitions"),
                    ])
                }
            }
            Some(SyntaxKind::Numbering) => Self::property_items(&[
                (
                    "apply_to_headings",
                    "Bind levels 0..N to Heading1..HeadingN (`true` / `false`)",
                ),
                (
                    "levels",
                    "Ordered list of level definitions (`[{ format: .decimal, text: \"%1.\", ... }]`)",
                ),
            ]),
            Some(SyntaxKind::DataStore) => Self::property_items(&[
                ("namespace", "Custom XML target namespace URI"),
                ("xml", "Literal custom XML payload"),
            ]),
            _ => {
                let mut items = Self::property_items(&[
                    (
                        "import",
                        "Import another Word DSL module (`import \"templates/thesis.wdsl\" as heu`)",
                    ),
                    (
                        "preset",
                        "Reusable page or doc_grid preset (`preset thesis_page: page { ... }`)",
                    ),
                    (
                        "bibliography",
                        "Declare `.bib` / CSL-JSON bibliography sources and citation style (`bibliography \"refs.bib\"`)",
                    ),
                    ("metadata", "Document metadata block"),
                    (
                        "settings",
                        "Document typography & compatibility settings block (`settings { ... }`)",
                    ),
                    ("theme", "Theme colors and fonts block"),
                    (
                        "style",
                        "Named or built-in style (`style name: paragraph | character | table { ... }` / `style word.styles.normal: paragraph { ... }`)",
                    ),
                    (
                        "numbering",
                        "Multilevel numbering definition (`numbering name { levels: [...] }`)",
                    ),
                    (
                        "data_store",
                        "Custom XML data store (`data_store name { xml: \"...\" }`)",
                    ),
                    (
                        "params",
                        "Typed immutable template parameters (`params { ... }`)",
                    ),
                    (
                        "enum",
                        "Closed enumeration type (`enum Status { Draft, Final }`)",
                    ),
                    ("let", "Immutable value binding (`let name = expr`)"),
                    ("fn", "Pure helper function (`fn name(...) -> Type = expr`)"),
                    ("component", "Reusable blocks or inline component"),
                ]);
                for item in &mut items {
                    item.kind = Some(CompletionItemKind::KEYWORD);
                }
                for decl in &index.enums {
                    items.push(Self::item(
                        &decl.name,
                        CompletionItemKind::ENUM,
                        "declared enum",
                        None,
                    ));
                }
                for (alias, ext) in &workspace.imports {
                    items.push(Self::item(
                        alias,
                        CompletionItemKind::MODULE,
                        &format!("imported module `{}`", ext.relative_path),
                        None,
                    ));
                }
                items
            }
        }
    }

    fn complete_general(
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
    ) -> Vec<CompletionItem> {
        let mut items = Vec::new();
        for entry in &index.lets {
            items.push(Self::item(
                &entry.name,
                CompletionItemKind::CONSTANT,
                &entry.detail,
                Some(&entry.documentation),
            ));
        }
        for entry in &index.functions {
            items.push(Self::item(
                &entry.name,
                CompletionItemKind::FUNCTION,
                &entry.detail,
                Some(&entry.documentation),
            ));
        }
        for entry in &index.components {
            items.push(Self::item(
                &entry.name,
                CompletionItemKind::FUNCTION,
                &entry.detail,
                Some(&entry.documentation),
            ));
        }
        for (alias, ext) in &workspace.imports {
            items.push(Self::item(
                alias,
                CompletionItemKind::MODULE,
                &format!("imported module `{}`", ext.relative_path),
                None,
            ));
        }
        items
    }

    fn property_items(entries: &[(&str, &str)]) -> Vec<CompletionItem> {
        entries
            .iter()
            .map(|(name, desc)| Self::item(name, CompletionItemKind::PROPERTY, desc, Some(desc)))
            .collect()
    }

    fn item(
        label: &str,
        kind: CompletionItemKind,
        detail: &str,
        documentation: Option<&str>,
    ) -> CompletionItem {
        CompletionItem {
            label: label.to_owned(),
            kind: Some(kind),
            detail: Some(detail.to_owned()),
            documentation: documentation.map(|value| {
                Documentation::MarkupContent(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: value.to_owned(),
                })
            }),
            ..CompletionItem::default()
        }
    }

    fn node_at_offset(root: &SyntaxNode, offset: u32) -> Option<SyntaxNode> {
        let clamped = offset.min(u32::from(root.text_range().end()));
        match root.token_at_offset(TextSize::new(clamped)) {
            TokenAtOffset::None => Some(root.clone()),
            TokenAtOffset::Single(token) => token.parent(),
            TokenAtOffset::Between(left, right) => right.parent().or_else(|| left.parent()),
        }
    }

    fn is_inside_preamble(node: &SyntaxNode) -> bool {
        node.ancestors()
            .any(|ancestor| ancestor.kind() == SyntaxKind::Preamble)
    }
}
