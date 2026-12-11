use lsp_types::{CompletionItem, CompletionItemKind, Documentation, MarkupContent, MarkupKind};
use rowan::{TextSize, TokenAtOffset};

use crate::syntax::{Parse, SyntaxKind, SyntaxNode};

use super::index::DocumentIndex;

pub(super) struct CompletionEngine;

impl CompletionEngine {
    pub(super) fn complete(
        source: &str,
        byte_offset: u32,
        parse: &Parse,
        index: &DocumentIndex,
    ) -> Vec<CompletionItem> {
        let clamped = (byte_offset as usize).min(source.len());
        let prefix = Self::safe_prefix(source, clamped);

        // 1. Member access after `<qualifier>.` (e.g. `styles.`, `numbering.`, `params.`, `word.`, `sdt.`, `theme.`, `<Enum>.`)
        if let Some(qualifier) = Self::member_access_qualifier(prefix) {
            let items = Self::complete_member_access(&qualifier, index);
            if !items.is_empty() {
                return items;
            }
        }

        // 2. String literal completions for bookmarks (`bookmark: "`, `@word.ref("`, `@word.page_ref("`) and list ids (`continue_from: "`)
        if let Some(items) = Self::complete_string_reference(prefix, index) {
            return items;
        }

        // 3. Dot-variant completion (e.g. `format: .`, `alignment: .`, `clear: .`)
        if Self::is_dot_variant_position(prefix) {
            let context_key = Self::enclosing_property_key(prefix);
            return Self::complete_dot_variants(context_key.as_deref(), index);
        }

        // 4. Directive / inline interpolation after `@`
        if Self::is_at_directive_position(prefix) {
            return Self::complete_at_directives(index);
        }

        // 5. Preamble keyword or block property completion
        if let Some(enclosing_node) = Self::node_at_offset(&parse.syntax(), clamped as u32)
            && Self::is_inside_preamble(&enclosing_node)
        {
            return Self::complete_preamble(&enclosing_node, index);
        }

        // 6. General fallback: user symbols + top directives
        Self::complete_general(index)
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

    fn complete_member_access(qualifier: &str, index: &DocumentIndex) -> Vec<CompletionItem> {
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
            "params" => index
                .params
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
                    "word.toc(levels: 1..=3)",
                    Some("Table of contents field (`TOC`)."),
                ),
                Self::item(
                    "ref",
                    CompletionItemKind::FUNCTION,
                    "word.ref(bookmark, hyperlink: true)",
                    Some("Cross-reference to a bookmark (`REF`)."),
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
                    Some("Built-in Word paragraph styles (`normal`, `heading1`..`heading9`)."),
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

    fn complete_string_reference(
        prefix: &str,
        index: &DocumentIndex,
    ) -> Option<Vec<CompletionItem>> {
        let last_quote = prefix.rfind('"')?;
        let before_quote = prefix[..last_quote].trim_end();
        // Ensure we are inside an unclosed string on the current line.
        let line_start = prefix.rfind('\n').map_or(0, |pos| pos + 1);
        let quote_count = prefix[line_start..].chars().filter(|&ch| ch == '"').count();
        if quote_count % 2 == 0 {
            return None;
        }
        if before_quote.ends_with("bookmark:")
            || before_quote.ends_with("word.ref(")
            || before_quote.ends_with("word.page_ref(")
        {
            return Some(
                index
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
                    .collect(),
            );
        }
        if before_quote.ends_with("continue_from:") {
            return Some(
                index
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
                    .collect(),
            );
        }
        None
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
            Some("format") => &[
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
            Some("alignment" | "align") => &["left", "center", "right", "justified", "distributed"],
            Some("break_type") => &["next_page", "continuous", "even_page", "odd_page"],
            Some("suffix") => &["tab", "space", "nothing"],
            Some("kind") => &[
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

    fn complete_at_directives(index: &DocumentIndex) -> Vec<CompletionItem> {
        let mut items: Vec<CompletionItem> = [
            ("document", "Explicit document root block (`@document { ... }`)"),
            ("section", "Page-setup section (`@section(page: ..., doc_grid: ..., break_type: .odd_page, page_numbering: ...) { ... }`)"),
            ("header", "Section header region (`@header(kind: .default) { ... }`; empty `{}` clears inheritance)"),
            ("footer", "Section footer region (`@footer(kind: .default) { ... }`; empty `{}` clears inheritance)"),
            ("p", "Explicit styled paragraph (`@p(style: styles.body)[...]`)"),
            ("heading", "Explicit heading (`@heading(1)[...]`)"),
            ("list", "Explicit list (`@list(kind: .ordered, numbering: numbering.legal) { ... }`)"),
            ("item", "Explicit list item (`@item[...]` or `@item { ... }`)"),
            ("table", "Table block (`@table(columns: [3cm, 5cm]) { ... }`)"),
            ("thead", "Repeating table header row (`@thead { ... }`)"),
            ("row", "Table row (`@row { ... }`)"),
            ("cell", "Table cell (`@cell[...]` or `@cell { ... }`)"),
            ("image", "Block or inline raster image (`@image(source: \"...\", size: { width: 8cm }, alt: \"...\")`)"),
            ("textbox", "Positioned textbox (`@textbox(width: ..., height: ..., text_direction: .vertical_rotated, fill: #FFFFFF, border: { width: 0.75pt, color: #000000 }) { ... }`)"),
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
            ("word.toc", "Table of contents block (`@word.toc(levels: 1..=3)`)"),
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
        items
    }

    fn complete_preamble(node: &SyntaxNode, index: &DocumentIndex) -> Vec<CompletionItem> {
        let container_kind = node.ancestors().find_map(|ancestor| {
            matches!(
                ancestor.kind(),
                SyntaxKind::Metadata
                    | SyntaxKind::Settings
                    | SyntaxKind::Theme
                    | SyntaxKind::Style
                    | SyntaxKind::Numbering
                    | SyntaxKind::DataStore
            )
            .then_some(ancestor.kind())
        });

        match container_kind {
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
            Some(SyntaxKind::Style) => Self::property_items(&[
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
            ]),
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
                    ("metadata", "Document metadata block"),
                    (
                        "settings",
                        "Document typography & compatibility settings block (`settings { ... }`)",
                    ),
                    ("theme", "Theme colors and fonts block"),
                    (
                        "style",
                        "Named or built-in style (`style name: paragraph { ... }` / `style word.styles.normal: paragraph { ... }`)",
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
                items
            }
        }
    }

    fn complete_general(index: &DocumentIndex) -> Vec<CompletionItem> {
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
