use lsp_types::{
    DocumentSymbol, GotoDefinitionResponse, Hover, HoverContents, Location, MarkupContent,
    MarkupKind, SymbolKind, Uri,
};
use rowan::{NodeOrToken, TextSize, TokenAtOffset};

use crate::source::{SourceFile, SourceSpan};
use crate::syntax::{Parse, SyntaxKind, SyntaxNode, SyntaxToken};

use super::index::{DocumentIndex, SourcePositions, SymbolEntry};

pub(super) struct NavigationEngine;

impl NavigationEngine {
    pub(super) fn document_symbols(
        source: &SourceFile,
        index: &DocumentIndex,
    ) -> Vec<DocumentSymbol> {
        let mut symbols = Vec::new();

        for entry in &index.params {
            symbols.push(Self::symbol_from_entry(source, entry, None));
        }
        for decl in &index.enums {
            let children: Vec<DocumentSymbol> = decl
                .variants
                .iter()
                .map(|(variant, span)| {
                    Self::make_symbol(
                        variant.clone(),
                        Some(format!("{}.{variant}", decl.name)),
                        SymbolKind::ENUM_MEMBER,
                        source,
                        *span,
                        *span,
                        None,
                    )
                })
                .collect();
            symbols.push(Self::make_symbol(
                decl.name.clone(),
                Some("enum".to_owned()),
                SymbolKind::ENUM,
                source,
                decl.full_span,
                decl.name_span,
                Some(children),
            ));
        }
        for entry in &index.lets {
            symbols.push(Self::symbol_from_entry(source, entry, None));
        }
        for entry in &index.functions {
            symbols.push(Self::symbol_from_entry(source, entry, None));
        }
        for entry in &index.components {
            symbols.push(Self::symbol_from_entry(source, entry, None));
        }
        for entry in &index.styles {
            symbols.push(Self::symbol_from_entry(source, entry, None));
        }
        for entry in &index.builtin_styles {
            symbols.push(Self::symbol_from_entry(source, entry, None));
        }
        for entry in &index.numberings {
            symbols.push(Self::symbol_from_entry(source, entry, None));
        }
        for entry in &index.data_stores {
            symbols.push(Self::symbol_from_entry(source, entry, None));
        }
        for heading in &index.headings {
            symbols.push(Self::make_symbol(
                heading.title.clone(),
                Some(format!("Heading {}", heading.level)),
                SymbolKind::STRING,
                source,
                heading.span,
                heading.span,
                None,
            ));
        }
        for entry in &index.bookmarks {
            symbols.push(Self::symbol_from_entry(source, entry, None));
        }
        for section in &index.sections {
            symbols.push(Self::make_symbol(
                section.label.clone(),
                Some("section".to_owned()),
                SymbolKind::MODULE,
                source,
                section.span,
                section.span,
                None,
            ));
        }

        symbols.sort_by_key(|sym| (sym.range.start.line, sym.range.start.character));
        symbols
    }

    pub(super) fn hover(
        source: &SourceFile,
        parse: &Parse,
        byte_offset: u32,
        index: &DocumentIndex,
    ) -> Option<Hover> {
        let token = Self::token_at(&parse.syntax(), byte_offset)?;
        let token_span = SourceSpan::from_range(token.text_range());

        if let Some((markdown, span)) = Self::resolve_hover_target(&token, index) {
            return Some(Hover {
                contents: HoverContents::Markup(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: markdown,
                }),
                range: Some(SourcePositions::range(source, span)),
            });
        }

        if token.kind() == SyntaxKind::Identifier
            && let Some(doc) = Self::builtin_keyword_doc(token.text())
        {
            return Some(Hover {
                contents: HoverContents::Markup(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: doc.to_owned(),
                }),
                range: Some(SourcePositions::range(source, token_span)),
            });
        }

        None
    }

    pub(super) fn goto_definition(
        source: &SourceFile,
        uri: &Uri,
        parse: &Parse,
        byte_offset: u32,
        index: &DocumentIndex,
    ) -> Option<GotoDefinitionResponse> {
        let token = Self::token_at(&parse.syntax(), byte_offset)?;
        let target_span = Self::resolve_definition_span(&token, index)?;
        let range = SourcePositions::range(source, target_span);
        Some(GotoDefinitionResponse::Scalar(Location {
            uri: uri.clone(),
            range,
        }))
    }

    fn resolve_hover_target(
        token: &SyntaxToken,
        index: &DocumentIndex,
    ) -> Option<(String, SourceSpan)> {
        let span = SourceSpan::from_range(token.text_range());

        if token.kind() == SyntaxKind::StringLiteral {
            let unquoted = DocumentIndex::unquote_string(token.text())?;
            if Self::is_bookmark_reference_string(token) {
                let entry = index.find_bookmark(&unquoted)?;
                return Some((entry.documentation.clone(), span));
            }
            if Self::is_continue_from_string(token) {
                let entry = index.find_list_id(&unquoted)?;
                return Some((entry.documentation.clone(), span));
            }
            return None;
        }

        if token.kind() != SyntaxKind::Identifier {
            return None;
        }

        // Qualified name lookup (`styles.lead`, `numbering.legal`, `params.title`, `Status.Approved`).
        if let Some(parts) = Self::qualified_name_parts(token)
            && let Some(doc) = Self::hover_qualified_parts(&parts, index)
        {
            return Some((doc, span));
        }

        // Directive hover (`@section`, `@word.ref`, `@sdt.date`, etc.).
        if let Some(directive_doc) = Self::hover_directive(token) {
            return Some((directive_doc, span));
        }

        // Named argument `store: <data_store>`
        if Self::is_named_arg_value(token, "store")
            && let Some(entry) = index.find_data_store(token.text())
        {
            return Some((entry.documentation.clone(), span));
        }

        // Direct user declarations
        if let Some(entry) = index.find_value_or_callable(token.text()) {
            return Some((entry.documentation.clone(), span));
        }
        if let Some(decl) = index.find_enum(token.text()) {
            let variants: Vec<&str> = decl.variants.iter().map(|(v, _)| v.as_str()).collect();
            return Some((
                format!(
                    "```word-dsl\nenum {} {{ {} }}\n```",
                    decl.name,
                    variants.join(", ")
                ),
                span,
            ));
        }
        if let Some(entry) = index.find_style(token.text()) {
            return Some((entry.documentation.clone(), span));
        }
        if let Some(entry) = index.find_numbering(token.text()) {
            return Some((entry.documentation.clone(), span));
        }
        if let Some(entry) = index.find_data_store(token.text()) {
            return Some((entry.documentation.clone(), span));
        }

        None
    }

    fn resolve_definition_span(token: &SyntaxToken, index: &DocumentIndex) -> Option<SourceSpan> {
        if token.kind() == SyntaxKind::StringLiteral {
            let unquoted = DocumentIndex::unquote_string(token.text())?;
            if Self::is_bookmark_reference_string(token) {
                return index.find_bookmark(&unquoted).map(|entry| entry.name_span);
            }
            if Self::is_continue_from_string(token) {
                return index.find_list_id(&unquoted).map(|entry| entry.name_span);
            }
            return None;
        }

        if token.kind() != SyntaxKind::Identifier {
            return None;
        }

        if let Some(parts) = Self::qualified_name_parts(token) {
            match parts.as_slice() {
                [prefix, name] if prefix == "styles" => {
                    return index.find_style(name).map(|entry| entry.name_span);
                }
                [prefix, name] if prefix == "numbering" => {
                    return index.find_numbering(name).map(|entry| entry.name_span);
                }
                [prefix, name] if prefix == "params" => {
                    return index.find_param(name).map(|entry| entry.name_span);
                }
                [w, s, name] if w == "word" && s == "styles" => {
                    return index.find_builtin_style(name).map(|entry| entry.name_span);
                }
                [enum_name, variant_name] => {
                    if let Some(decl) = index.find_enum(enum_name) {
                        if token.text() == enum_name {
                            return Some(decl.name_span);
                        }
                        if let Some((_, span)) =
                            decl.variants.iter().find(|(v, _)| v == variant_name)
                        {
                            return Some(*span);
                        }
                    }
                }
                _ => {}
            }
        }

        if Self::is_named_arg_value(token, "store")
            && let Some(entry) = index.find_data_store(token.text())
        {
            return Some(entry.name_span);
        }

        if let Some(decl) = index.find_enum(token.text()) {
            return Some(decl.name_span);
        }
        if let Some(entry) = index.find_value_or_callable(token.text()) {
            return Some(entry.name_span);
        }
        if let Some(entry) = index.find_data_store(token.text()) {
            return Some(entry.name_span);
        }

        None
    }

    fn hover_qualified_parts(parts: &[String], index: &DocumentIndex) -> Option<String> {
        match parts {
            [prefix, name] if prefix == "styles" => {
                index.find_style(name).map(|entry| entry.documentation.clone())
            }
            [prefix, name] if prefix == "numbering" => {
                index.find_numbering(name).map(|entry| entry.documentation.clone())
            }
            [prefix, name] if prefix == "params" => {
                index.find_param(name).map(|entry| entry.documentation.clone())
            }
            [w, s, name] if w == "word" && s == "styles" => {
                if let Some(entry) = index.find_builtin_style(name) {
                    return Some(entry.documentation.clone());
                }
                matches!(
                    name.as_str(),
                    "normal"
                        | "heading1"
                        | "heading2"
                        | "heading3"
                        | "heading4"
                        | "heading5"
                        | "heading6"
                        | "heading7"
                        | "heading8"
                        | "heading9"
                )
                .then(|| {
                    format!(
                        "```word-dsl\nword.styles.{name}\n```\nBuilt-in Word paragraph style. Customize via `style word.styles.{name}: paragraph {{ ... }}` or reference via `@word.style_ref(word.styles.{name})`."
                    )
                })
            }
            [enum_name, variant_name] => index.find_enum(enum_name).and_then(|decl| {
                decl.variants
                    .iter()
                    .find(|(v, _)| v == variant_name)
                    .map(|_| format!("```word-dsl\n{enum_name}.{variant_name}\n```\nEnum variant of `{enum_name}`."))
            }),
            _ => None,
        }
    }

    fn qualified_name_parts(token: &SyntaxToken) -> Option<Vec<String>> {
        let parent = token.parent()?;
        if !matches!(
            parent.kind(),
            SyntaxKind::QualifiedNameExpression | SyntaxKind::MatchPattern
        ) {
            return None;
        }
        let idents: Vec<String> = parent
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|tok| tok.kind() == SyntaxKind::Identifier)
            .map(|tok| tok.text().to_owned())
            .collect();
        (idents.len() >= 2).then_some(idents)
    }

    fn hover_directive(token: &SyntaxToken) -> Option<String> {
        let parent = token.parent()?;
        let has_at = parent
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .any(|tok| tok.kind() == SyntaxKind::At)
            || (parent.kind() == SyntaxKind::FieldCall
                && parent.parent().is_some_and(|grandparent| {
                    grandparent
                        .children_with_tokens()
                        .filter_map(NodeOrToken::into_token)
                        .any(|tok| tok.kind() == SyntaxKind::At)
                }));
        if !has_at {
            return None;
        }
        let doc = match parent.kind() {
            SyntaxKind::Document => "**`@document`** — Explicit document root container.",
            SyntaxKind::Section => {
                "**`@section`** — Page-setup section (`page`, `columns`, `line_numbering`, `break_type`, `page_numbering`, `doc_grid`)."
            }
            SyntaxKind::Header => {
                "**`@header`** — Section header region (`kind: .default | .first | .even`; empty `{}` clears inheritance)."
            }
            SyntaxKind::Footer => {
                "**`@footer`** — Section footer region (`kind: .default | .first | .even`; empty `{}` clears inheritance)."
            }
            SyntaxKind::Paragraph => {
                "**`@p`** — Explicit styled paragraph (`style`, `alignment`, `space_before`, `space_after`, ...)."
            }
            SyntaxKind::Heading => {
                "**`@heading`** — Explicit heading (`@heading(1)[...]` or `# ...`)."
            }
            SyntaxKind::List => {
                "**`@list`** — Explicit list (`kind: .bullet | .ordered`, `numbering`, `start`, `id`, `continue_from`)."
            }
            SyntaxKind::ListItem => {
                "**`@item`** — Explicit list item (`@item[...]` or multi-block `@item { ... }`)."
            }
            SyntaxKind::Table => {
                "**`@table`** — Word table (`columns`, `layout`, `borders`, `cell_padding`)."
            }
            SyntaxKind::TableHeader => "**`@thead`** — Repeating table header row.",
            SyntaxKind::TableRow => "**`@row`** — Table row (`cant_split`, `height`).",
            SyntaxKind::TableCell => {
                "**`@cell`** — Table cell (`colspan`, `rowspan`, `background`, `vertical_align`)."
            }
            SyntaxKind::Image => {
                "**`@image`** — Block or inline raster image (`source`, `size`, `alt`, `alignment`, `keep_with_next`)."
            }
            SyntaxKind::Textbox => {
                "**`@textbox`** — Positioned Word textbox (`width`, `height`, `x`, `y`, `wrap`, `text_direction`, `vertical_alignment`, `fill`, `border`, ...)."
            }
            SyntaxKind::Toc => {
                "**`@word.toc`** — Word Table of Contents field (`levels`, `hyperlinks`, `placeholder`)."
            }
            SyntaxKind::BreakBlock => {
                "**`@page_break` / `@column_break`** — Explicit page or column break block."
            }
            SyntaxKind::InlineBreak => {
                "**`@br`** — Inline line break (`@br` or `@br(clear: .none | .left | .right | .all)`)."
            }
            SyntaxKind::InlineTab => "**`@tab`** — Inline tab stop advance.",
            SyntaxKind::InlineSymbol => {
                "**`@symbol`** — Inline font symbol glyph (`@symbol(font: \"Wingdings 2\", char: \"F052\")`)."
            }
            SyntaxKind::Link => {
                "**`@link`** — External hyperlink (`url: \"...\"`) or internal bookmark link (`bookmark: \"...\"`)."
            }
            SyntaxKind::Span => {
                "**`@span`** — Inline character style or run override (`style`, `bold`, `italic`, `color`, `fit_width`, ...)."
            }
            SyntaxKind::Bookmark => {
                "**`@bookmark`** — Named bookmark anchor target for `@link`, `@word.ref`, and `@word.page_ref`."
            }
            SyntaxKind::Comment => "**`@comment`** — Word review comment anchored to inline text.",
            SyntaxKind::Revision => {
                "**`@ins` / `@del`** — Word tracked insertion or deletion revision."
            }
            SyntaxKind::Note => "**`@footnote` / `@endnote`** — Word footnote or endnote.",
            SyntaxKind::ContentControl => {
                "**`@sdt.*`** — OOXML Structured Document Tag (content control)."
            }
            SyntaxKind::FieldInterpolation | SyntaxKind::FieldCall => {
                "**`@word.*`** — Word dynamic field (`page`, `pages`, `toc`, `ref`, `page_ref`, `style_ref`)."
            }
            _ => return None,
        };
        Some(doc.to_owned())
    }

    fn builtin_keyword_doc(ident: &str) -> Option<&'static str> {
        match ident {
            "metadata" => Some(
                "**`metadata`** — Document package core properties (`title`, `author`, `language`, ...).",
            ),
            "settings" => Some(
                "**`settings`** — Document typography, East Asian layout, default tab stop, and default language settings (`punctuation_compression`, `punctuation_kerning`, `east_asia_layout`, `default_tab_stop`, `latin_language`, `east_asia_language`).",
            ),
            "theme" => Some("**`theme`** — Global document color and font theme."),
            "style" => Some(
                "**`style`** — Reusable or built-in style (`style name: paragraph { ... }` / `style word.styles.normal: paragraph { ... }`).",
            ),
            "numbering" => Some(
                "**`numbering`** — Reusable multilevel numbering definition (`levels`, `apply_to_headings`).",
            ),
            "data_store" => Some("**`data_store`** — Custom XML data store for SDT data bindings."),
            "params" => Some("**`params`** — Typed immutable template input parameters."),
            "enum" => Some("**`enum`** — Closed named enumeration type."),
            "let" => Some("**`let`** — Immutable compile-time constant binding."),
            "fn" => Some("**`fn`** — Pure, total helper function evaluated at compile time."),
            "component" => {
                Some("**`component`** — Reusable `blocks` or `inline` markup component.")
            }
            _ => None,
        }
    }

    fn is_bookmark_reference_string(token: &SyntaxToken) -> bool {
        let Some(parent) = token.parent() else {
            return false;
        };
        for ancestor in parent.ancestors() {
            if ancestor.kind() == SyntaxKind::NamedArgument
                && Self::first_ident(&ancestor).is_some_and(|tok| tok.text() == "bookmark")
            {
                return true;
            }
            if ancestor.kind() == SyntaxKind::FieldCall {
                let is_ref_call = ancestor
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .filter(|tok| tok.kind() == SyntaxKind::Identifier)
                    .any(|tok| matches!(tok.text(), "ref" | "page_ref"));
                if is_ref_call {
                    return true;
                }
            }
        }
        false
    }

    fn is_continue_from_string(token: &SyntaxToken) -> bool {
        let Some(parent) = token.parent() else {
            return false;
        };
        parent.ancestors().any(|ancestor| {
            ancestor.kind() == SyntaxKind::NamedArgument
                && Self::first_ident(&ancestor).is_some_and(|tok| tok.text() == "continue_from")
        })
    }

    fn is_named_arg_value(token: &SyntaxToken, arg_name: &str) -> bool {
        let Some(parent) = token.parent() else {
            return false;
        };
        parent.ancestors().any(|ancestor| {
            ancestor.kind() == SyntaxKind::NamedArgument
                && Self::first_ident(&ancestor).is_some_and(|tok| tok.text() == arg_name)
        })
    }

    fn first_ident(node: &SyntaxNode) -> Option<SyntaxToken> {
        node.children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|tok| tok.kind() == SyntaxKind::Identifier)
    }

    fn token_at(root: &SyntaxNode, offset: u32) -> Option<SyntaxToken> {
        let clamped = offset.min(u32::from(root.text_range().end()));
        match root.token_at_offset(TextSize::new(clamped)) {
            TokenAtOffset::None => None,
            TokenAtOffset::Single(token) => Some(token),
            TokenAtOffset::Between(left, right) => {
                if matches!(
                    right.kind(),
                    SyntaxKind::Identifier | SyntaxKind::StringLiteral
                ) {
                    Some(right)
                } else {
                    Some(left)
                }
            }
        }
    }

    fn symbol_from_entry(
        source: &SourceFile,
        entry: &SymbolEntry,
        children: Option<Vec<DocumentSymbol>>,
    ) -> DocumentSymbol {
        Self::make_symbol(
            entry.name.clone(),
            Some(entry.detail.clone()),
            entry.symbol_kind,
            source,
            entry.full_span,
            entry.name_span,
            children,
        )
    }

    #[allow(deprecated)]
    fn make_symbol(
        name: String,
        detail: Option<String>,
        kind: SymbolKind,
        source: &SourceFile,
        full_span: SourceSpan,
        selection_span: SourceSpan,
        children: Option<Vec<DocumentSymbol>>,
    ) -> DocumentSymbol {
        let safe_selection = if selection_span.start() >= full_span.start()
            && selection_span.end() <= full_span.end()
        {
            selection_span
        } else {
            full_span
        };
        DocumentSymbol {
            name,
            detail,
            kind,
            tags: None,
            deprecated: None,
            range: SourcePositions::range(source, full_span),
            selection_range: SourcePositions::range(source, safe_selection),
            children,
        }
    }
}
