use lsp_types::{
    DocumentSymbol, GotoDefinitionResponse, Hover, HoverContents, Location, MarkupContent,
    MarkupKind, Position, Range, SymbolKind, Uri,
};
use rowan::{NodeOrToken, TextSize, TokenAtOffset};

use crate::bib::BibFormatter;
use crate::source::{SourceFile, SourceSpan};
use crate::syntax::{Parse, SyntaxKind, SyntaxNode, SyntaxToken};

use super::index::{DocumentIndex, ExternalModule, SourcePositions, SymbolEntry, WorkspaceContext};

pub(super) struct NavigationEngine;

impl NavigationEngine {
    pub(super) fn document_symbols(
        source: &SourceFile,
        index: &DocumentIndex,
    ) -> Vec<DocumentSymbol> {
        let mut symbols = Vec::new();

        for entry in &index.imports {
            symbols.push(Self::make_symbol(
                entry.alias.clone(),
                Some(format!("import \"{}\"", entry.raw_path)),
                SymbolKind::MODULE,
                source,
                entry.full_span,
                entry.alias_span,
                None,
            ));
        }
        for entry in &index.bib_sources {
            symbols.push(Self::make_symbol(
                entry.raw_path.clone(),
                Some("bibliography".to_owned()),
                SymbolKind::FILE,
                source,
                entry.full_span,
                entry.path_span,
                None,
            ));
        }
        for entry in &index.presets {
            symbols.push(Self::symbol_from_entry(source, entry, None));
        }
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
        workspace: &WorkspaceContext,
        declaring_rel_path: &str,
    ) -> Option<Hover> {
        let token = Self::token_at(&parse.syntax(), byte_offset)?;
        let token_span = SourceSpan::from_range(token.text_range());

        if let Some((markdown, span)) =
            Self::resolve_hover_target(&token, index, workspace, declaring_rel_path)
        {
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
        workspace: &WorkspaceContext,
        declaring_rel_path: &str,
    ) -> Option<GotoDefinitionResponse> {
        let token = Self::token_at(&parse.syntax(), byte_offset)?;
        let location = Self::resolve_definition_location(
            &token,
            source,
            uri,
            index,
            workspace,
            declaring_rel_path,
        )?;
        Some(GotoDefinitionResponse::Scalar(location))
    }

    fn resolve_hover_target(
        token: &SyntaxToken,
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
        declaring_rel_path: &str,
    ) -> Option<(String, SourceSpan)> {
        let span = SourceSpan::from_range(token.text_range());

        if token.kind() == SyntaxKind::StringLiteral {
            let unquoted = DocumentIndex::unquote_string(token.text())?;
            if Self::is_module_path_string(token)
                && let Some(ext) =
                    workspace.resolve_include_by_raw_path(declaring_rel_path, &unquoted)
            {
                let summary = Self::module_summary(ext);
                return Some((summary, span));
            }
            if Self::is_bib_path_string(token)
                && let Some(bib) =
                    workspace.resolve_bib_file_by_raw_path(declaring_rel_path, &unquoted)
            {
                return Some((
                    format!(
                        "**Bibliography `{}`**\n\n- Entries: {}",
                        bib.relative_path, bib.entry_count
                    ),
                    span,
                ));
            }
            if Self::is_cite_key_string(token)
                && let Some(bib) = workspace.find_bib_entry(&unquoted)
            {
                return Some((BibFormatter::format_hover_summary(&bib.entry), span));
            }
            if Self::is_bookmark_reference_string(token) {
                if let Some(entry) = index.find_bookmark(&unquoted) {
                    return Some((entry.documentation.clone(), span));
                }
                if let Some((ext, entry)) = workspace.find_bookmark(&unquoted) {
                    return Some((
                        format!(
                            "{}\n\n*Defined in `{}`*",
                            entry.documentation, ext.relative_path
                        ),
                        span,
                    ));
                }
                return None;
            }
            if Self::is_continue_from_string(token) {
                if let Some(entry) = index.find_list_id(&unquoted) {
                    return Some((entry.documentation.clone(), span));
                }
                if let Some((ext, entry)) = workspace.find_list_id(&unquoted) {
                    return Some((
                        format!(
                            "{}\n\n*Defined in `{}`*",
                            entry.documentation, ext.relative_path
                        ),
                        span,
                    ));
                }
                return None;
            }
            return None;
        }

        if token.kind() != SyntaxKind::Identifier {
            return None;
        }

        // Qualified name lookup (`styles.lead`, `heu.styles.body_cn`, `heu.thesis_page`, `heu.Status.Approved`, etc.).
        if let Some(parts) = Self::qualified_name_parts(token)
            && let Some(doc) = Self::hover_qualified_parts(&parts, index, workspace)
        {
            return Some((doc, span));
        }

        // Directive hover (`@section`, `@include`, `@children`, `@word.ref`, `@sdt.date`, etc.).
        if let Some(directive_doc) = Self::hover_directive(token) {
            return Some((directive_doc, span));
        }

        // Import alias hover (`heu`)
        if let Some(ext) = workspace.resolve_import(token.text()) {
            return Some((Self::module_summary(ext), span));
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
        if let Some(entry) = index.find_preset(token.text()) {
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

    fn resolve_definition_location(
        token: &SyntaxToken,
        source: &SourceFile,
        uri: &Uri,
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
        declaring_rel_path: &str,
    ) -> Option<Location> {
        if token.kind() == SyntaxKind::StringLiteral {
            let unquoted = DocumentIndex::unquote_string(token.text())?;
            if Self::is_module_path_string(token) {
                let ext = workspace.resolve_include_by_raw_path(declaring_rel_path, &unquoted)?;
                return Some(Location {
                    uri: ext.uri.clone(),
                    range: Range::new(Position::new(0, 0), Position::new(0, 0)),
                });
            }
            if Self::is_bib_path_string(token) {
                let bib = workspace.resolve_bib_file_by_raw_path(declaring_rel_path, &unquoted)?;
                return Some(Location {
                    uri: bib.uri.clone(),
                    range: Range::new(Position::new(0, 0), Position::new(0, 0)),
                });
            }
            if Self::is_cite_key_string(token) {
                let bib = workspace.find_bib_entry(&unquoted)?;
                let bib_source = SourceFile::new(&bib.source)?;
                let target_span = SourceSpan::from_range(rowan::TextRange::new(
                    rowan::TextSize::new(bib.entry.source_byte_start),
                    rowan::TextSize::new(bib.entry.source_byte_end),
                ));
                return Some(Location {
                    uri: bib.uri.clone(),
                    range: SourcePositions::range(&bib_source, target_span),
                });
            }
            if Self::is_bookmark_reference_string(token) {
                if let Some(entry) = index.find_bookmark(&unquoted) {
                    return Some(Self::local_location(source, uri, entry.name_span));
                }
                if let Some((ext, entry)) = workspace.find_bookmark(&unquoted) {
                    return Self::external_location(ext, entry.name_span);
                }
                return None;
            }
            if Self::is_continue_from_string(token) {
                if let Some(entry) = index.find_list_id(&unquoted) {
                    return Some(Self::local_location(source, uri, entry.name_span));
                }
                if let Some((ext, entry)) = workspace.find_list_id(&unquoted) {
                    return Self::external_location(ext, entry.name_span);
                }
                return None;
            }
            return None;
        }

        if token.kind() != SyntaxKind::Identifier {
            return None;
        }

        if let Some(parts) = Self::qualified_name_parts(token)
            && let Some(location) =
                Self::resolve_qualified_definition(token, &parts, source, uri, index, workspace)
        {
            return Some(location);
        }

        if let Some(imp) = index.find_import(token.text()) {
            if let Some(ext) = workspace.resolve_import(&imp.alias) {
                return Some(Location {
                    uri: ext.uri.clone(),
                    range: Range::new(Position::new(0, 0), Position::new(0, 0)),
                });
            }
            return Some(Self::local_location(source, uri, imp.alias_span));
        }

        if Self::is_named_arg_value(token, "store")
            && let Some(entry) = index.find_data_store(token.text())
        {
            return Some(Self::local_location(source, uri, entry.name_span));
        }

        if let Some(decl) = index.find_enum(token.text()) {
            return Some(Self::local_location(source, uri, decl.name_span));
        }
        if let Some(entry) = index.find_preset(token.text()) {
            return Some(Self::local_location(source, uri, entry.name_span));
        }
        if let Some(entry) = index.find_value_or_callable(token.text()) {
            return Some(Self::local_location(source, uri, entry.name_span));
        }
        if let Some(entry) = index.find_data_store(token.text()) {
            return Some(Self::local_location(source, uri, entry.name_span));
        }

        None
    }

    fn resolve_qualified_definition(
        token: &SyntaxToken,
        parts: &[String],
        source: &SourceFile,
        uri: &Uri,
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
    ) -> Option<Location> {
        match parts {
            [prefix, name] if prefix == "styles" => index
                .find_style(name)
                .map(|entry| Self::local_location(source, uri, entry.name_span)),
            [prefix, name] if prefix == "numbering" => index
                .find_numbering(name)
                .map(|entry| Self::local_location(source, uri, entry.name_span)),
            [prefix, name] if prefix == "presets" => index
                .find_preset(name)
                .map(|entry| Self::local_location(source, uri, entry.name_span)),
            [prefix, name] if prefix == "data_stores" => index
                .find_data_store(name)
                .map(|entry| Self::local_location(source, uri, entry.name_span)),
            [prefix, name] if prefix == "params" => {
                if let Some(entry) = index.find_param(name) {
                    return Some(Self::local_location(source, uri, entry.name_span));
                }
                if let Some(parent) = &workspace.inherited_parent
                    && let Some(entry) = parent.index.find_param(name)
                {
                    return Self::external_location(parent, entry.name_span);
                }
                None
            }
            [w, s, name] if w == "word" && s == "styles" => index
                .find_builtin_style(name)
                .map(|entry| Self::local_location(source, uri, entry.name_span)),
            [alias, ns, name] if workspace.resolve_import(alias).is_some() => {
                if token.text() == alias
                    && let Some(imp) = index.find_import(alias)
                {
                    return Some(Self::local_location(source, uri, imp.alias_span));
                }
                let ext = workspace.resolve_import(alias)?;
                match ns.as_str() {
                    "styles" => ext
                        .index
                        .find_style(name)
                        .and_then(|entry| Self::external_location(ext, entry.name_span)),
                    "numbering" => ext
                        .index
                        .find_numbering(name)
                        .and_then(|entry| Self::external_location(ext, entry.name_span)),
                    "data_stores" => ext
                        .index
                        .find_data_store(name)
                        .and_then(|entry| Self::external_location(ext, entry.name_span)),
                    "presets" => ext
                        .index
                        .find_preset(name)
                        .and_then(|entry| Self::external_location(ext, entry.name_span)),
                    enum_name => {
                        let decl = ext.index.find_enum(enum_name)?;
                        if token.text() == enum_name {
                            return Self::external_location(ext, decl.name_span);
                        }
                        decl.variants
                            .iter()
                            .find(|(v, _)| v == name)
                            .and_then(|(_, span)| Self::external_location(ext, *span))
                    }
                }
            }
            [alias, name] if workspace.resolve_import(alias).is_some() => {
                if token.text() == alias
                    && let Some(imp) = index.find_import(alias)
                {
                    return Some(Self::local_location(source, uri, imp.alias_span));
                }
                let ext = workspace.resolve_import(alias)?;
                if let Some(entry) = ext.index.find_exported_member(name) {
                    return Self::external_location(ext, entry.name_span);
                }
                if let Some(decl) = ext.index.find_enum(name) {
                    return Self::external_location(ext, decl.name_span);
                }
                None
            }
            [enum_name, variant_name] => {
                let decl = index.find_enum(enum_name)?;
                if token.text() == enum_name {
                    return Some(Self::local_location(source, uri, decl.name_span));
                }
                decl.variants
                    .iter()
                    .find(|(v, _)| v == variant_name)
                    .map(|(_, span)| Self::local_location(source, uri, *span))
            }
            _ => None,
        }
    }

    fn hover_qualified_parts(
        parts: &[String],
        index: &DocumentIndex,
        workspace: &WorkspaceContext,
    ) -> Option<String> {
        match parts {
            [prefix, name] if prefix == "styles" => {
                index.find_style(name).map(|entry| entry.documentation.clone())
            }
            [prefix, name] if prefix == "numbering" => index
                .find_numbering(name)
                .map(|entry| entry.documentation.clone()),
            [prefix, name] if prefix == "presets" => index
                .find_preset(name)
                .map(|entry| entry.documentation.clone()),
            [prefix, name] if prefix == "data_stores" => index
                .find_data_store(name)
                .map(|entry| entry.documentation.clone()),
            [prefix, name] if prefix == "params" => index
                .find_param(name)
                .map(|entry| entry.documentation.clone())
                .or_else(|| {
                    workspace
                        .inherited_parent
                        .as_deref()
                        .and_then(|parent| {
                            parent.index.find_param(name).map(|entry| {
                                format!(
                                    "{}\n\n*Defined in `{}`*",
                                    entry.documentation, parent.relative_path
                                )
                            })
                        })
                }),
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
                        | "toc1"
                        | "toc2"
                        | "toc3"
                        | "toc4"
                        | "toc5"
                        | "toc6"
                        | "toc7"
                        | "toc8"
                        | "toc9"
                )
                .then(|| {
                    format!(
                        "```word-dsl\nword.styles.{name}\n```\nBuilt-in Word paragraph style. Customize via `style word.styles.{name}: paragraph {{ ... }}` or reference via `@word.style_ref(word.styles.{name})`."
                    )
                })
            }
            [alias, ns, name] if workspace.resolve_import(alias).is_some() => {
                let ext = workspace.resolve_import(alias)?;
                let doc = match ns.as_str() {
                    "styles" => ext.index.find_style(name).map(|e| e.documentation.clone()),
                    "numbering" => ext
                        .index
                        .find_numbering(name)
                        .map(|e| e.documentation.clone()),
                    "data_stores" => ext
                        .index
                        .find_data_store(name)
                        .map(|e| e.documentation.clone()),
                    "presets" => ext.index.find_preset(name).map(|e| e.documentation.clone()),
                    enum_name => ext.index.find_enum(enum_name).and_then(|decl| {
                        decl.variants
                            .iter()
                            .find(|(v, _)| v == name)
                            .map(|_| {
                                format!(
                                    "```word-dsl\n{alias}.{enum_name}.{name}\n```\nEnum variant of `{enum_name}`."
                                )
                            })
                    }),
                }?;
                Some(format!("{doc}\n\n*Imported from `{}`*", ext.relative_path))
            }
            [alias, name] if workspace.resolve_import(alias).is_some() => {
                let ext = workspace.resolve_import(alias)?;
                if let Some(entry) = ext.index.find_exported_member(name) {
                    return Some(format!(
                        "{}\n\n*Imported from `{}`*",
                        entry.documentation, ext.relative_path
                    ));
                }
                if let Some(decl) = ext.index.find_enum(name) {
                    let variants: Vec<&str> =
                        decl.variants.iter().map(|(v, _)| v.as_str()).collect();
                    return Some(format!(
                        "```word-dsl\nenum {} {{ {} }}\n```\n\n*Imported from `{}`*",
                        decl.name,
                        variants.join(", "),
                        ext.relative_path
                    ));
                }
                None
            }
            [enum_name, variant_name] => index.find_enum(enum_name).and_then(|decl| {
                decl.variants
                    .iter()
                    .find(|(v, _)| v == variant_name)
                    .map(|_| {
                        format!(
                            "```word-dsl\n{enum_name}.{variant_name}\n```\nEnum variant of `{enum_name}`."
                        )
                    })
            }),
            _ => None,
        }
    }

    fn module_summary(ext: &ExternalModule) -> String {
        format!(
            "**Module `{}`**\n\n- Styles: {}\n- Presets: {}\n- Components: {}\n- Functions: {}\n- Numberings: {}",
            ext.relative_path,
            ext.index.styles.len(),
            ext.index.presets.len(),
            ext.index.components.len(),
            ext.index.functions.len(),
            ext.index.numberings.len(),
        )
    }

    fn local_location(source: &SourceFile, uri: &Uri, span: SourceSpan) -> Location {
        Location {
            uri: uri.clone(),
            range: SourcePositions::range(source, span),
        }
    }

    fn external_location(ext: &ExternalModule, span: SourceSpan) -> Option<Location> {
        let source = SourceFile::new(&ext.source)?;
        Some(Location {
            uri: ext.uri.clone(),
            range: SourcePositions::range(&source, span),
        })
    }

    fn is_module_path_string(token: &SyntaxToken) -> bool {
        let Some(parent) = token.parent() else {
            return false;
        };
        parent.ancestors().any(|ancestor| {
            matches!(
                ancestor.kind(),
                SyntaxKind::Import | SyntaxKind::IncludeDirective
            )
        })
    }

    fn is_bib_path_string(token: &SyntaxToken) -> bool {
        let Some(parent) = token.parent() else {
            return false;
        };
        parent
            .ancestors()
            .any(|ancestor| ancestor.kind() == SyntaxKind::Bibliography)
    }

    fn is_cite_key_string(token: &SyntaxToken) -> bool {
        let Some(parent) = token.parent() else {
            return false;
        };
        let mut inside_positional = false;
        for ancestor in parent.ancestors() {
            if ancestor.kind() == SyntaxKind::PositionalArgument {
                inside_positional = true;
            }
            if ancestor.kind() == SyntaxKind::Cite {
                return inside_positional;
            }
        }
        false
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
                "**`@section`** — Page-setup section (`page`, `columns`, `line_numbering`, `break_type`, `page_numbering`, `doc_grid`, `different_first_page`, `prose_style`)."
            }
            SyntaxKind::ProseScope => {
                "**`@prose`** — Lexical paragraph style scope for bare Markdown prose paragraphs (`@prose(styles.body_cn) { ... }`, `@prose(style: styles.quote) { ... }`, or `@prose(.none) { ... }`)."
            }
            SyntaxKind::IncludeDirective => {
                "**`@include`** — Splices an external Word DSL chapter or partial file (`@include(\"chapters/ch1.wdsl\")` or `@include \"chapters/ch1.wdsl\"`)."
            }
            SyntaxKind::ChildrenDirective => {
                "**`@children`** — Expands the caller's `{ ... }` children blocks inside a `blocks` component."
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
                "**`@table`** — Word table (`style`, `columns`, `layout`, `width`, `alignment`, `borders`, `cell_margins`, `shading`)."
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
            SyntaxKind::MathBlock => {
                "**`@math` / `$$...$$`** — Native OMML display equation block (`number`, `label`, `alignment`, `style`, `spacing`, `size`, `color`, `expr`)."
            }
            SyntaxKind::CodeBlock => {
                "**`@code`** — Compile-time syntax-highlighted code block emitting native Word runs (`lang`, `line_numbers`, `start_line`, `theme: .light | .mono | .dark`, `title`, `highlight_lines`, `font`, `size`, `tab_width`, `source`)."
            }
            SyntaxKind::InlineMath => {
                "**`@math[...]` / `$...$`** — Native OMML inline equation (`display`, `size`, `color`, `expr`)."
            }
            SyntaxKind::Toc => {
                "**`@word.toc` / `@word.tof` / `@word.tot` / `@word.list_of`** — Table of Contents, Table of Figures, Table of Tables, or custom SEQ caption directory."
            }
            SyntaxKind::Caption => {
                "**`@caption`** — Auto-numbered figure, table, equation, or custom sequence caption backed by native Word `SEQ` fields (`@caption(.figure, label: \"fig_1\")[Title]`)."
            }
            SyntaxKind::BibliographyBlock => {
                "**`@bibliography`** — Renders the formatted bibliography list (`style: .gb_t_7714 | .ieee | .apa | .mla | .chicago`, `sort`, `entry_style`, `hanging_indent`, `include_uncited`)."
            }
            SyntaxKind::Cite => {
                "**`@cite`** — Inline citation reference (`@cite(\"key1\", \"key2\", mode: .superscript | .inline | .narrative, locator: \"...\")`) with auto-numbering, range compression (`[1-3]`), and clickable bibliography links."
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
                "**`@word.*`** — Word dynamic field (`page`, `pages`, `toc`, `tof`, `tot`, `list_of`, `seq`, `ref`, `page_ref`, `style_ref`)."
            }
            _ => return None,
        };
        Some(doc.to_owned())
    }

    fn builtin_keyword_doc(ident: &str) -> Option<&'static str> {
        match ident {
            "import" => Some(
                "**`import`** — Imports styles, presets, components, functions, bindings, and document-level baseline settings under an alias (`import \"templates/thesis.wdsl\" as heu`).",
            ),
            "preset" => Some(
                "**`preset`** — Reusable `page` or `doc_grid` section preset (`preset thesis_page: page { ... }`).",
            ),
            "bibliography" => Some(
                "**`bibliography`** — Declares `.bib` / CSL-JSON bibliography files and default citation options (`bibliography \"refs.bib\"` or `bibliography { sources: [...], style: .gb_t_7714 }`).",
            ),
            "metadata" => Some(
                "**`metadata`** — Document package core properties (`title`, `author`, `language`, ...).",
            ),
            "settings" => Some(
                "**`settings`** — Document typography, East Asian layout, default tab stop, default language, and OMML math settings (`punctuation_compression`, `punctuation_kerning`, `east_asia_layout`, `default_tab_stop`, `latin_language`, `east_asia_language`, `math`).",
            ),
            "theme" => Some("**`theme`** — Global document color and font theme."),
            "style" => Some(
                "**`style`** — Reusable or built-in style (`style name: paragraph | character | table { ... }` / `style word.styles.normal: paragraph { ... }`).",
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
