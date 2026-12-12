use super::*;
use crate::bib::{BibDatabase, BibLoadError, BibSortOrder, CitationMode, CitationStyle};

impl SurfaceDesugar<'_> {
    pub(super) fn lower_bibliographies(
        graph: Option<&ModuleGraph>,
        declarations: Vec<(ModuleId, syntax::BibliographyDecl)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (BibDatabase, BibliographySettings) {
        let mut db = BibDatabase::new();
        let mut loaded_paths = IndexMap::<String, ()>::new();
        let mut settings_candidates = Vec::<(ModuleId, BibliographySettings, SourceSpan)>::new();

        // Parse all bibliography source files loaded by ModuleGraph in deterministic module order.
        if let Some(graph) = graph {
            for &module_id in graph.evaluation_order() {
                for (normalized_path, span) in graph.module(module_id).bib_sources() {
                    if loaded_paths.insert(normalized_path.clone(), ()).is_some() {
                        continue;
                    }
                    let Some(raw) = graph.bib_file(normalized_path) else {
                        continue;
                    };
                    if let Err(err) = db.load_str(normalized_path, raw) {
                        let diag = match err {
                            BibLoadError::Parse { .. } => {
                                Diagnostic::invalid_bibliography_syntax(&err.to_string(), *span)
                            }
                            BibLoadError::DuplicateKey { .. } => {
                                Diagnostic::duplicate_bibliography_key(&err.to_string(), *span)
                            }
                        };
                        diagnostics.push(diag);
                    }
                }
            }
        }

        // Validate and merge bibliography option blocks per module (allowing multiple path lines
        // while keeping option properties consistent and template-inheritable).
        let mut per_module_options =
            IndexMap::<ModuleId, (BibliographySettings, SourceSpan)>::new();
        for (module_id, decl) in declarations {
            let file_id = module_id.raw();
            let origin = decl.origin().with_file_id(file_id);
            if decl.path_token().is_some() {
                continue;
            }
            let mut local_settings = BibliographySettings::default();
            let mut has_options = false;
            let mut seen = IndexMap::<String, ()>::new();
            let before = diagnostics.len();

            for prop in decl.properties() {
                let prop_origin = prop.origin();
                let Some(name_token) = prop.name() else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "parsed bibliography property has no name",
                        prop_origin,
                    ));
                    continue;
                };
                let name = name_token.text();
                if seen.insert(name.to_owned(), ()).is_some() {
                    diagnostics.push(Diagnostic::duplicate_bibliography_property(
                        name,
                        prop_origin,
                    ));
                    continue;
                }
                let Some(value) = prop.value() else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "parsed bibliography property has no value",
                        prop_origin,
                    ));
                    continue;
                };
                match name {
                    "source" => {
                        let valid = value
                            .scalar_token()
                            .is_some_and(|t| t.kind() == syntax::SyntaxKind::StringLiteral);
                        if !valid {
                            diagnostics.push(Diagnostic::invalid_bibliography_property(
                                name,
                                "a string file path literal",
                                value.origin(),
                            ));
                        }
                    }
                    "sources" => {
                        let valid = if let Some(token) = value.scalar_token() {
                            token.kind() == syntax::SyntaxKind::StringLiteral
                        } else if let Some(list) = value.list() {
                            let mut all_strings = true;
                            for item in list.items() {
                                if !item
                                    .scalar_token()
                                    .is_some_and(|t| t.kind() == syntax::SyntaxKind::StringLiteral)
                                {
                                    all_strings = false;
                                }
                            }
                            all_strings
                        } else {
                            false
                        };
                        if !valid {
                            diagnostics.push(Diagnostic::invalid_bibliography_property(
                                name,
                                "a string path literal or list of string path literals",
                                value.origin(),
                            ));
                        }
                    }
                    "style" => {
                        has_options = true;
                        let parsed = Self::dot_variant_text(&value)
                            .and_then(|v| CitationStyle::from_variant(&v));
                        if let Some(style) = parsed {
                            local_settings.style = Some(style);
                        } else {
                            diagnostics.push(Diagnostic::invalid_bibliography_property(
                                name,
                                "`.gb_t_7714`, `.ieee`, `.apa`, `.mla`, or `.chicago`",
                                value.origin(),
                            ));
                        }
                    }
                    "sort" => {
                        has_options = true;
                        let parsed = Self::dot_variant_text(&value)
                            .and_then(|v| BibSortOrder::from_variant(&v));
                        if let Some(sort) = parsed {
                            local_settings.sort = Some(sort);
                        } else {
                            diagnostics.push(Diagnostic::invalid_bibliography_property(
                                name,
                                "`.citation_order`, `.author_year`, or `.source_order`",
                                value.origin(),
                            ));
                        }
                    }
                    "superscript" => {
                        has_options = true;
                        local_settings.superscript = Self::lower_bib_bool(value, name, diagnostics);
                    }
                    "compress" => {
                        has_options = true;
                        local_settings.compress = Self::lower_bib_bool(value, name, diagnostics);
                    }
                    "links" => {
                        has_options = true;
                        local_settings.links = Self::lower_bib_bool(value, name, diagnostics);
                    }
                    "numbering" => {
                        has_options = true;
                        let parsed = Self::dot_variant_text(&value)
                            .and_then(|v| BibliographyNumbering::from_variant(&v));
                        if let Some(mode) = parsed {
                            local_settings.numbering = Some(mode);
                            local_settings.numbering_origin = Some(value.origin());
                        } else {
                            diagnostics.push(Diagnostic::invalid_bibliography_property(
                                name,
                                "`.static` or `.native_list`",
                                value.origin(),
                            ));
                        }
                    }
                    _ => diagnostics.push(Diagnostic::unsupported_bibliography_property(
                        name,
                        prop_origin,
                    )),
                }
            }
            if seen.is_empty() {
                diagnostics.push(Diagnostic::invalid_bibliography_property(
                    "bibliography",
                    "at least one property or a source path",
                    decl.origin(),
                ));
            }
            ModuleGraph::stamp_diagnostics(diagnostics, before, module_id);

            if has_options {
                let entry = per_module_options
                    .entry(module_id)
                    .or_insert((BibliographySettings::default(), origin));
                if let Some(s) = local_settings.style {
                    entry.0.style = Some(s);
                }
                if let Some(s) = local_settings.sort {
                    entry.0.sort = Some(s);
                }
                if let Some(v) = local_settings.superscript {
                    entry.0.superscript = Some(v);
                }
                if let Some(v) = local_settings.compress {
                    entry.0.compress = Some(v);
                }
                if let Some(v) = local_settings.links {
                    entry.0.links = Some(v);
                }
                if let Some(v) = local_settings.numbering {
                    entry.0.numbering = Some(v);
                    entry.0.numbering_origin = local_settings.numbering_origin;
                }
            }
        }

        for (module_id, (settings, origin)) in per_module_options {
            settings_candidates.push((module_id, settings, origin));
        }
        let resolved_settings =
            Self::resolve_singleton(graph, "bibliography", settings_candidates, diagnostics)
                .unwrap_or_default();

        (db, resolved_settings)
    }

    pub(super) fn lower_settings_captions(
        expression: syntax::Expression,
        module_id: ModuleId,
        style_names: StyleNames<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> CaptionSettings {
        let mut settings = CaptionSettings::default();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                "captions",
                "a record `{ figure: { ... }, table: { ... }, equation: { ... } }`",
                expression.origin(),
            ));
            return settings;
        };
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                continue;
            };
            let name = name_token.text();
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_settings_property(name, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                continue;
            };
            match name {
                "figure" => {
                    settings.figure = Self::lower_caption_kind_config(
                        value,
                        name,
                        module_id,
                        style_names,
                        diagnostics,
                    );
                }
                "table" => {
                    settings.table = Self::lower_caption_kind_config(
                        value,
                        name,
                        module_id,
                        style_names,
                        diagnostics,
                    );
                }
                "equation" => {
                    settings.equation = Self::lower_caption_kind_config(
                        value,
                        name,
                        module_id,
                        style_names,
                        diagnostics,
                    );
                }
                _ => diagnostics.push(Diagnostic::unsupported_settings_property(
                    name,
                    field_origin,
                )),
            }
        }
        settings
    }

    fn lower_caption_kind_config(
        expression: syntax::Expression,
        kind_name: &str,
        module_id: ModuleId,
        style_names: StyleNames<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> CaptionKindConfig {
        let mut config = CaptionKindConfig::default();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                kind_name,
                "a caption configuration record `{ ... }`",
                expression.origin(),
            ));
            return config;
        };
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                continue;
            };
            let name = name_token.text();
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_settings_property(name, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                continue;
            };
            match name {
                "seq" => {
                    config.seq = Self::lower_non_empty_settings_string(value, name, diagnostics);
                }
                "prefix" => {
                    config.prefix = Self::lower_any_settings_string(value, name, diagnostics);
                }
                "suffix" => {
                    config.suffix = Self::lower_any_settings_string(value, name, diagnostics);
                }
                "separator" => {
                    config.separator = Self::lower_any_settings_string(value, name, diagnostics);
                }
                "chapter_separator" => {
                    config.chapter_separator =
                        Self::lower_any_settings_string(value, name, diagnostics);
                }
                "chapter_level" => {
                    config.chapter_level =
                        Self::lower_chapter_level(value, name, true, diagnostics);
                }
                "format" => {
                    let parsed = Self::dot_variant_text(&value)
                        .and_then(|v| SeqNumberFormat::from_variant(&v));
                    if let Some(fmt) = parsed {
                        config.format = Some(fmt);
                    } else {
                        diagnostics.push(Diagnostic::invalid_settings_property(
                            name,
                            "`.arabic`, `.upper_roman`, `.lower_roman`, `.upper_letter`, or `.lower_letter`",
                            value.origin(),
                        ));
                    }
                }
                "style" => {
                    config.style = Self::lower_paragraph_style_reference_in_module(
                        value,
                        module_id,
                        style_names,
                        diagnostics,
                    );
                }
                "alignment" => {
                    let parsed = Self::dot_variant_text(&value).and_then(|v| match v.as_str() {
                        "left" => Some(ParagraphAlignment::Left),
                        "center" => Some(ParagraphAlignment::Center),
                        "right" => Some(ParagraphAlignment::Right),
                        "justified" => Some(ParagraphAlignment::Justified),
                        "distributed" => Some(ParagraphAlignment::Distributed),
                        _ => None,
                    });
                    if let Some(align) = parsed {
                        config.alignment = Some(align);
                    } else {
                        diagnostics.push(Diagnostic::invalid_settings_property(
                            name,
                            "`.left`, `.center`, `.right`, `.justified`, or `.distributed`",
                            value.origin(),
                        ));
                    }
                }
                "keep_with_next" => {
                    config.keep_with_next =
                        Self::lower_settings_bool_value(value, name, diagnostics);
                }
                _ => diagnostics.push(Diagnostic::unsupported_settings_property(
                    name,
                    field_origin,
                )),
            }
        }
        config
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_caption(
        caption: syntax::CaptionBlock,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<CaptionBlock, Vec<Diagnostic>> {
        let origin = caption.origin();
        let mut diagnostics = Vec::new();
        let mut kind: Option<CaptionKind> = None;
        let mut seq_override: Option<String> = None;
        let mut label_name: Option<BookmarkName> = None;
        let mut prefix: Option<String> = None;
        let mut suffix: Option<String> = None;
        let mut separator: Option<String> = None;
        let mut chapter_level: Option<u8> = None;
        let mut chapter_separator: Option<String> = None;
        let mut format: Option<SeqNumberFormat> = None;
        let mut restart: Option<u32> = None;
        let mut style: Option<ParagraphStyleId> = None;
        let mut alignment: Option<ParagraphAlignment> = None;
        let mut spacing = ParagraphSpacing::default();
        let mut keep_with_next: Option<bool> = None;
        let mut seen = IndexMap::<String, ()>::new();

        for argument in caption.call_arguments() {
            let arg_origin = argument.origin();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed caption argument has no value",
                    arg_origin,
                ));
                continue;
            };
            let Some(name_token) = argument.name() else {
                if seen.insert("kind".to_owned(), ()).is_some() {
                    diagnostics.push(Diagnostic::duplicate_caption_argument("kind", arg_origin));
                    continue;
                }
                if let Some(variant) = Self::dot_variant_text(&value) {
                    match variant.as_str() {
                        "figure" => kind = Some(CaptionKind::Figure),
                        "table" => kind = Some(CaptionKind::Table),
                        "equation" => kind = Some(CaptionKind::Equation),
                        _ => diagnostics.push(Diagnostic::invalid_caption_argument(
                            "kind",
                            "`.figure`, `.table`, `.equation`, or a custom string sequence identifier",
                            value.origin(),
                        )),
                    }
                } else if let Some((text, _)) = Self::lower_dynamic_string_arg(
                    value.clone(),
                    content_controls,
                    &mut diagnostics,
                ) {
                    if text.is_empty() {
                        diagnostics.push(Diagnostic::invalid_caption_argument(
                            "kind",
                            "a non-empty sequence identifier string",
                            value.origin(),
                        ));
                    } else {
                        kind = Some(CaptionKind::Custom(text));
                    }
                } else {
                    diagnostics.push(Diagnostic::invalid_caption_argument(
                        "kind",
                        "`.figure`, `.table`, `.equation`, or a custom string sequence identifier",
                        value.origin(),
                    ));
                }
                continue;
            };

            let name = name_token.text();
            let name_span = SourceSpan::from_range(name_token.text_range());
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_caption_argument(name, name_span));
                continue;
            }
            match name {
                "kind" => {
                    if let Some(variant) = Self::dot_variant_text(&value) {
                        match variant.as_str() {
                            "figure" => kind = Some(CaptionKind::Figure),
                            "table" => kind = Some(CaptionKind::Table),
                            "equation" => kind = Some(CaptionKind::Equation),
                            _ => diagnostics.push(Diagnostic::invalid_caption_argument(
                                name,
                                "`.figure`, `.table`, or `.equation`",
                                value.origin(),
                            )),
                        }
                    } else {
                        diagnostics.push(Diagnostic::invalid_caption_argument(
                            name,
                            "`.figure`, `.table`, or `.equation`",
                            value.origin(),
                        ));
                    }
                }
                "seq" => {
                    if let Some((text, span)) =
                        Self::lower_dynamic_string_arg(value, content_controls, &mut diagnostics)
                    {
                        if text.is_empty() {
                            diagnostics.push(Diagnostic::invalid_caption_argument(
                                name,
                                "a non-empty sequence identifier string",
                                span,
                            ));
                        } else {
                            seq_override = Some(text);
                        }
                    } else {
                        diagnostics.push(Diagnostic::invalid_caption_argument(
                            name,
                            "a non-empty sequence identifier string",
                            name_span,
                        ));
                    }
                }
                "label" => {
                    if let Some((text, span)) =
                        Self::lower_dynamic_string_arg(value, content_controls, &mut diagnostics)
                    {
                        if text.is_empty() {
                            diagnostics.push(Diagnostic::invalid_caption_argument(
                                name,
                                "a non-empty bookmark label string",
                                span,
                            ));
                        } else {
                            label_name = Some(BookmarkName::new(text, span));
                        }
                    } else {
                        diagnostics.push(Diagnostic::invalid_caption_argument(
                            name,
                            "a non-empty bookmark label string",
                            name_span,
                        ));
                    }
                }
                "prefix" => {
                    if let Some((text, _)) =
                        Self::lower_dynamic_string_arg(value, content_controls, &mut diagnostics)
                    {
                        prefix = Some(text);
                    } else {
                        diagnostics.push(Diagnostic::invalid_caption_argument(
                            name, "a string", name_span,
                        ));
                    }
                }
                "suffix" => {
                    if let Some((text, _)) =
                        Self::lower_dynamic_string_arg(value, content_controls, &mut diagnostics)
                    {
                        suffix = Some(text);
                    } else {
                        diagnostics.push(Diagnostic::invalid_caption_argument(
                            name, "a string", name_span,
                        ));
                    }
                }
                "separator" => {
                    if let Some((text, _)) =
                        Self::lower_dynamic_string_arg(value, content_controls, &mut diagnostics)
                    {
                        separator = Some(text);
                    } else {
                        diagnostics.push(Diagnostic::invalid_caption_argument(
                            name, "a string", name_span,
                        ));
                    }
                }
                "chapter_level" => {
                    chapter_level = Self::lower_chapter_level(value, name, false, &mut diagnostics);
                }
                "chapter_separator" => {
                    if let Some((text, _)) =
                        Self::lower_dynamic_string_arg(value, content_controls, &mut diagnostics)
                    {
                        chapter_separator = Some(text);
                    } else {
                        diagnostics.push(Diagnostic::invalid_caption_argument(
                            name, "a string", name_span,
                        ));
                    }
                }
                "format" => {
                    let parsed = Self::dot_variant_text(&value)
                        .and_then(|v| SeqNumberFormat::from_variant(&v));
                    if let Some(fmt) = parsed {
                        format = Some(fmt);
                    } else {
                        diagnostics.push(Diagnostic::invalid_caption_argument(
                            name,
                            "`.arabic`, `.upper_roman`, `.lower_roman`, `.upper_letter`, or `.lower_letter`",
                            value.origin(),
                        ));
                    }
                }
                "restart" => {
                    restart = Self::lower_positive_u32(value, name, false, &mut diagnostics);
                }
                "style" => {
                    style =
                        Self::lower_paragraph_style_reference(value, style_names, &mut diagnostics);
                }
                "alignment" => {
                    let parsed = Self::dot_variant_text(&value).and_then(|v| match v.as_str() {
                        "left" => Some(ParagraphAlignment::Left),
                        "center" => Some(ParagraphAlignment::Center),
                        "right" => Some(ParagraphAlignment::Right),
                        "justified" => Some(ParagraphAlignment::Justified),
                        "distributed" => Some(ParagraphAlignment::Distributed),
                        _ => None,
                    });
                    if let Some(align) = parsed {
                        alignment = Some(align);
                    } else {
                        diagnostics.push(Diagnostic::invalid_caption_argument(
                            name,
                            "`.left`, `.center`, `.right`, `.justified`, or `.distributed`",
                            value.origin(),
                        ));
                    }
                }
                "spacing" => {
                    spacing = Self::lower_paragraph_spacing(
                        value,
                        DiagnosticReporter::Caption,
                        &mut diagnostics,
                    );
                }
                "keep_with_next" => {
                    let parsed = (!value.is_negative())
                        .then(|| value.scalar_token())
                        .flatten()
                        .as_ref()
                        .and_then(|t| match t.text() {
                            "true" => Some(true),
                            "false" => Some(false),
                            _ => None,
                        });
                    if let Some(flag) = parsed {
                        keep_with_next = Some(flag);
                    } else {
                        diagnostics.push(Diagnostic::invalid_caption_argument(
                            name,
                            "`true` or `false`",
                            value.origin(),
                        ));
                    }
                }
                _ => diagnostics.push(Diagnostic::unsupported_caption_argument(name, name_span)),
            }
        }

        let resolved_kind = match (kind, &seq_override) {
            (Some(k), _) => Some(k),
            (None, Some(seq)) => Some(CaptionKind::Custom(seq.clone())),
            (None, None) => {
                diagnostics.push(Diagnostic::missing_caption_argument(origin));
                None
            }
        };

        let label = if let Some(name) = label_name {
            Self::register_block_label(name, bookmarks, story, &mut diagnostics)
        } else {
            None
        };

        let content = match caption.content() {
            Some(seq) => match Self::lower_inline_sequence(
                seq,
                style_names,
                content_controls,
                notes,
                bookmarks,
                comments,
                revisions,
                story,
            ) {
                Ok(seq) => seq,
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    InlineSequence::new()
                }
            },
            None => InlineSequence::new(),
        };

        if diagnostics.is_empty() {
            Ok(CaptionBlock {
                kind: resolved_kind.expect("validated caption has a kind"),
                label,
                seq_override,
                prefix,
                suffix,
                separator,
                chapter_level,
                chapter_separator,
                format,
                restart,
                style,
                alignment,
                spacing,
                keep_with_next,
                content,
                origin,
            })
        } else {
            Err(diagnostics)
        }
    }

    pub(super) fn lower_bibliography_block(
        bib: syntax::BibliographyBlock,
        style_names: StyleNames<'_>,
    ) -> Result<BibliographyBlock, Vec<Diagnostic>> {
        let origin = bib.origin();
        let mut diagnostics = Vec::new();
        let mut style: Option<CitationStyle> = None;
        let mut sort: Option<BibSortOrder> = None;
        let mut numbering: Option<(BibliographyNumbering, SourceSpan)> = None;
        let mut entry_style: Option<ParagraphStyleId> = None;
        let mut hanging_indent: Option<Length> = None;
        let mut spacing = ParagraphSpacing::default();
        let mut include_uncited = false;
        let mut nocite = Vec::new();
        let mut seen = IndexMap::<String, ()>::new();

        for argument in bib.call_arguments() {
            let arg_origin = argument.origin();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed bibliography argument has no value",
                    arg_origin,
                ));
                continue;
            };
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::invalid_bibliography_property(
                    "bibliography",
                    "named arguments such as `style: .gb_t_7714`",
                    arg_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let name_span = SourceSpan::from_range(name_token.text_range());
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_bibliography_property(name, name_span));
                continue;
            }
            match name {
                "style" => {
                    let parsed = Self::dot_variant_text(&value)
                        .and_then(|v| CitationStyle::from_variant(&v));
                    if let Some(s) = parsed {
                        style = Some(s);
                    } else {
                        diagnostics.push(Diagnostic::invalid_bibliography_property(
                            name,
                            "`.gb_t_7714`, `.ieee`, `.apa`, `.mla`, or `.chicago`",
                            value.origin(),
                        ));
                    }
                }
                "sort" => {
                    let parsed =
                        Self::dot_variant_text(&value).and_then(|v| BibSortOrder::from_variant(&v));
                    if let Some(s) = parsed {
                        sort = Some(s);
                    } else {
                        diagnostics.push(Diagnostic::invalid_bibliography_property(
                            name,
                            "`.citation_order`, `.author_year`, or `.source_order`",
                            value.origin(),
                        ));
                    }
                }
                "entry_style" => {
                    entry_style =
                        Self::lower_paragraph_style_reference(value, style_names, &mut diagnostics);
                }
                "numbering" => {
                    let parsed = Self::dot_variant_text(&value)
                        .and_then(|v| BibliographyNumbering::from_variant(&v));
                    if let Some(mode) = parsed {
                        numbering = Some((mode, value.origin()));
                    } else {
                        diagnostics.push(Diagnostic::invalid_bibliography_property(
                            name,
                            "`.static` or `.native_list`",
                            value.origin(),
                        ));
                    }
                }
                "hanging_indent" => {
                    hanging_indent =
                        Self::lower_nonnegative_bib_length(value, name, &mut diagnostics);
                }
                "spacing" => {
                    spacing = Self::lower_paragraph_spacing(
                        value,
                        DiagnosticReporter::Bibliography,
                        &mut diagnostics,
                    );
                }
                "include_uncited" => {
                    if let Some(flag) = Self::lower_bib_bool(value, name, &mut diagnostics) {
                        include_uncited = flag;
                    }
                }
                "nocite" => {
                    if let Some(list) = value.list() {
                        for item in list.items() {
                            let item_origin = item.origin();
                            if let Some(token) = item.scalar_token().filter(|t| {
                                !item.is_negative() && t.kind() == syntax::SyntaxKind::StringLiteral
                            }) {
                                match Self::decode_string_literal(token.text(), item_origin) {
                                    Ok((text, _)) if !text.is_empty() => {
                                        nocite.push((text, item_origin));
                                    }
                                    Ok(_) => {
                                        diagnostics.push(Diagnostic::invalid_bibliography_property(
                                            name,
                                            "non-empty citation key strings",
                                            item_origin,
                                        ))
                                    }
                                    Err(diag) => diagnostics.push(diag),
                                }
                            } else {
                                diagnostics.push(Diagnostic::invalid_bibliography_property(
                                    name,
                                    "a list of citation key strings",
                                    item_origin,
                                ));
                            }
                        }
                    } else {
                        diagnostics.push(Diagnostic::invalid_bibliography_property(
                            name,
                            "a list of citation key strings",
                            value.origin(),
                        ));
                    }
                }
                _ => diagnostics.push(Diagnostic::unsupported_bibliography_property(
                    name, name_span,
                )),
            }
        }

        if diagnostics.is_empty() {
            Ok(BibliographyBlock {
                style,
                sort,
                numbering,
                entry_style,
                hanging_indent,
                spacing,
                include_uncited,
                nocite,
                origin,
            })
        } else {
            Err(diagnostics)
        }
    }

    pub(super) fn lower_cite(
        cite: syntax::CiteInline,
        content_controls: &ContentControlContext<'_>,
    ) -> Result<CiteInline, Vec<Diagnostic>> {
        let file_id = content_controls.current_file_id();
        let origin = cite.origin().with_file_id(file_id);
        let mut diagnostics = Vec::new();
        let mut keys = Vec::new();
        let mut mode: Option<CitationMode> = None;
        let mut locator: Option<String> = None;
        let mut prefix: Option<String> = None;
        let mut suffix: Option<String> = None;
        let mut seen = IndexMap::<String, ()>::new();

        for argument in cite.call_arguments() {
            let arg_origin = argument.origin().with_file_id(file_id);
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed cite argument has no value",
                    arg_origin,
                ));
                continue;
            };
            let Some(name_token) = argument.name() else {
                if let Some((text, span)) =
                    Self::lower_dynamic_string_arg(value, content_controls, &mut diagnostics)
                {
                    let span = span.with_file_id(file_id);
                    if text.is_empty() {
                        diagnostics.push(Diagnostic::invalid_cite_argument(
                            "key",
                            "a non-empty citation key string",
                            span,
                        ));
                    } else {
                        keys.push((text, span));
                    }
                } else {
                    diagnostics.push(Diagnostic::invalid_cite_argument(
                        "key",
                        "a non-empty citation key string",
                        arg_origin,
                    ));
                }
                continue;
            };
            let name = name_token.text();
            let name_span = SourceSpan::from_range(name_token.text_range()).with_file_id(file_id);
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_cite_argument(name, name_span));
                continue;
            }
            match name {
                "mode" => {
                    let parsed =
                        Self::dot_variant_text(&value).and_then(|v| CitationMode::from_variant(&v));
                    if let Some(m) = parsed {
                        mode = Some(m);
                    } else {
                        diagnostics.push(Diagnostic::invalid_cite_argument(
                            name,
                            "`.superscript`, `.inline`, or `.narrative`",
                            value.origin().with_file_id(file_id),
                        ));
                    }
                }
                "locator" | "pages" => {
                    if let Some((text, _)) =
                        Self::lower_dynamic_string_arg(value, content_controls, &mut diagnostics)
                    {
                        locator = Some(text);
                    } else {
                        diagnostics.push(Diagnostic::invalid_cite_argument(
                            name, "a string", name_span,
                        ));
                    }
                }
                "prefix" => {
                    if let Some((text, _)) =
                        Self::lower_dynamic_string_arg(value, content_controls, &mut diagnostics)
                    {
                        prefix = Some(text);
                    } else {
                        diagnostics.push(Diagnostic::invalid_cite_argument(
                            name, "a string", name_span,
                        ));
                    }
                }
                "suffix" => {
                    if let Some((text, _)) =
                        Self::lower_dynamic_string_arg(value, content_controls, &mut diagnostics)
                    {
                        suffix = Some(text);
                    } else {
                        diagnostics.push(Diagnostic::invalid_cite_argument(
                            name, "a string", name_span,
                        ));
                    }
                }
                _ => diagnostics.push(Diagnostic::unsupported_cite_argument(name, name_span)),
            }
        }

        if keys.is_empty() && diagnostics.is_empty() {
            diagnostics.push(Diagnostic::missing_cite_argument(origin));
        }

        if diagnostics.is_empty() {
            Ok(CiteInline {
                keys,
                mode,
                locator,
                prefix,
                suffix,
                origin,
            })
        } else {
            Err(diagnostics)
        }
    }

    pub(super) fn lower_seq_field(
        call: &syntax::FieldCall,
        origin: SourceSpan,
    ) -> Result<InlineFieldIntent, Vec<Diagnostic>> {
        const CONSTRUCTOR: &str = "word.seq";
        let mut identifier: Option<String> = None;
        let mut format = SeqNumberFormat::Arabic;
        let mut reset_at_heading: Option<u8> = None;
        let mut restart: Option<u32> = None;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();

        for argument in call.call_arguments() {
            let arg_origin = argument.origin();
            let Some(value) = argument.value() else {
                continue;
            };
            let Some(name_token) = argument.name() else {
                if seen.insert("name".to_owned(), ()).is_some() {
                    diagnostics.push(Diagnostic::duplicate_field_argument(
                        CONSTRUCTOR,
                        "name",
                        arg_origin,
                    ));
                    continue;
                }
                identifier =
                    Self::lower_seq_name_expr(CONSTRUCTOR, "name", value, &mut diagnostics);
                continue;
            };
            let name = name_token.text();
            let name_span = SourceSpan::from_range(name_token.text_range());
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_field_argument(
                    CONSTRUCTOR,
                    name,
                    name_span,
                ));
                continue;
            }
            match name {
                "name" | "seq" => {
                    identifier =
                        Self::lower_seq_name_expr(CONSTRUCTOR, name, value, &mut diagnostics);
                }
                "format" => {
                    let parsed = Self::dot_variant_text(&value)
                        .and_then(|v| SeqNumberFormat::from_variant(&v));
                    if let Some(fmt) = parsed {
                        format = fmt;
                    } else {
                        diagnostics.push(Diagnostic::invalid_field_argument(
                            CONSTRUCTOR,
                            name,
                            "`.arabic`, `.upper_roman`, `.lower_roman`, `.upper_letter`, or `.lower_letter`",
                            value.origin(),
                        ));
                    }
                }
                "reset_at_heading" | "chapter_level" => {
                    let parsed = (!value.is_negative())
                        .then(|| value.scalar_token())
                        .flatten()
                        .filter(|t| t.kind() == syntax::SyntaxKind::IntegerLiteral)
                        .and_then(|t| t.text().parse::<u8>().ok())
                        .filter(|&v| (1..=9).contains(&v));
                    if let Some(level) = parsed {
                        reset_at_heading = Some(level);
                    } else {
                        diagnostics.push(Diagnostic::invalid_field_argument(
                            CONSTRUCTOR,
                            name,
                            "an integer heading level from `1` to `9`",
                            value.origin(),
                        ));
                    }
                }
                "restart" => {
                    let parsed = (!value.is_negative())
                        .then(|| value.scalar_token())
                        .flatten()
                        .filter(|t| t.kind() == syntax::SyntaxKind::IntegerLiteral)
                        .and_then(|t| t.text().parse::<u32>().ok())
                        .filter(|&v| v >= 1);
                    if let Some(num) = parsed {
                        restart = Some(num);
                    } else {
                        diagnostics.push(Diagnostic::invalid_field_argument(
                            CONSTRUCTOR,
                            name,
                            "a positive integer",
                            value.origin(),
                        ));
                    }
                }
                _ => diagnostics.push(Diagnostic::unsupported_field_argument(
                    CONSTRUCTOR,
                    name,
                    name_span,
                )),
            }
        }

        let Some(identifier) = identifier else {
            if diagnostics.is_empty() {
                diagnostics.push(Diagnostic::missing_field_argument(
                    CONSTRUCTOR,
                    "name",
                    origin,
                ));
            }
            return Err(diagnostics);
        };
        if diagnostics.is_empty() {
            Ok(InlineFieldIntent::new(
                InlineFieldKind::Seq {
                    identifier,
                    format,
                    reset_at_heading,
                    restart,
                    cached_result: None,
                },
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }

    pub(super) fn lower_list_of_captions(
        toc: syntax::Toc,
        directive: &str,
        caption_settings: &CaptionSettings,
    ) -> Result<TableOfContentsIntent, Vec<Diagnostic>> {
        let constructor = format!("word.{directive}");
        let origin = toc.origin();
        let mut sequence: Option<String> = match directive {
            "tof" => Some(caption_settings.effective_figure_seq().to_owned()),
            "tot" => Some(caption_settings.effective_table_seq().to_owned()),
            _ => None,
        };
        let mut include_page_numbers = true;
        let mut hyperlinks = true;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();

        for argument in toc.call_arguments() {
            let arg_origin = argument.origin();
            let Some(value) = argument.value() else {
                continue;
            };
            let Some(name_token) = argument.name() else {
                if seen.insert("seq".to_owned(), ()).is_some() {
                    diagnostics.push(Diagnostic::duplicate_field_argument(
                        &constructor,
                        "seq",
                        arg_origin,
                    ));
                    continue;
                }
                sequence = Self::lower_seq_name_expr(&constructor, "seq", value, &mut diagnostics);
                continue;
            };
            let name = name_token.text();
            let name_span = SourceSpan::from_range(name_token.text_range());
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_field_argument(
                    &constructor,
                    name,
                    name_span,
                ));
                continue;
            }
            match name {
                "seq" | "label" => {
                    sequence =
                        Self::lower_seq_name_expr(&constructor, name, value, &mut diagnostics);
                }
                "include_page_numbers" => {
                    match Self::lower_field_boolean(&constructor, name, value) {
                        Ok(flag) => include_page_numbers = flag,
                        Err(diag) => diagnostics.push(diag),
                    }
                }
                "hyperlinks" => match Self::lower_field_boolean(&constructor, name, value) {
                    Ok(flag) => hyperlinks = flag,
                    Err(diag) => diagnostics.push(diag),
                },
                _ => diagnostics.push(Diagnostic::unsupported_field_argument(
                    &constructor,
                    name,
                    name_span,
                )),
            }
        }

        let Some(sequence) = sequence else {
            if diagnostics.is_empty() {
                diagnostics.push(Diagnostic::missing_field_argument(
                    &constructor,
                    "seq",
                    origin,
                ));
            }
            return Err(diagnostics);
        };
        if diagnostics.is_empty() {
            Ok(TableOfContentsIntent::new(
                TocTarget::Sequence(sequence),
                include_page_numbers,
                hyperlinks,
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_seq_name_expr(
        constructor: &str,
        arg_name: &str,
        value: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        let Some(token) = value
            .scalar_token()
            .filter(|t| !value.is_negative() && t.kind() == syntax::SyntaxKind::StringLiteral)
        else {
            diagnostics.push(Diagnostic::invalid_field_argument(
                constructor,
                arg_name,
                "a non-empty string",
                value.origin(),
            ));
            return None;
        };
        let span = SourceSpan::from_range(token.text_range());
        match Self::decode_string_literal(token.text(), span) {
            Ok((text, _)) if !text.is_empty() => Some(text),
            Ok(_) => {
                diagnostics.push(Diagnostic::invalid_field_argument(
                    constructor,
                    arg_name,
                    "a non-empty string",
                    span,
                ));
                None
            }
            Err(diag) => {
                diagnostics.push(diag);
                None
            }
        }
    }

    fn register_block_label(
        name: BookmarkName,
        bookmarks: &mut BookmarkCatalog,
        story: ContentStory,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<CoreBookmarkId> {
        let story_allowed = match story {
            ContentStory::Main | ContentStory::HeaderFooter | ContentStory::CommentAnchor => true,
            ContentStory::Note => {
                diagnostics.push(Diagnostic::bookmark_in_unsupported_story(
                    "notes",
                    name.origin(),
                ));
                false
            }
            ContentStory::CommentBody => {
                diagnostics.push(Diagnostic::bookmark_in_unsupported_story(
                    "comments",
                    name.origin(),
                ));
                false
            }
            ContentStory::TextBox => {
                diagnostics.push(Diagnostic::bookmark_in_unsupported_story(
                    "text boxes",
                    name.origin(),
                ));
                false
            }
        };
        if !story_allowed {
            return None;
        }
        let duplicate_name = name.value().to_owned();
        let duplicate_origin = name.origin();
        match bookmarks.register(name) {
            Ok(id) => Some(id),
            Err(_) => {
                diagnostics.push(Diagnostic::duplicate_bookmark(
                    &duplicate_name,
                    duplicate_origin,
                ));
                None
            }
        }
    }

    fn lower_dynamic_string_arg(
        value: syntax::Expression,
        content_controls: &ContentControlContext<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<(String, SourceSpan)> {
        let span = value.origin();
        if let Some(evaluated) = content_controls.constructor_string(span) {
            return Some((evaluated.to_owned(), span));
        }
        let token = value
            .scalar_token()
            .filter(|t| !value.is_negative() && t.kind() == syntax::SyntaxKind::StringLiteral)?;
        let token_span = SourceSpan::from_range(token.text_range());
        match Self::decode_string_literal(token.text(), token_span) {
            Ok((text, _)) => Some((text, token_span)),
            Err(diag) => {
                diagnostics.push(diag);
                None
            }
        }
    }

    fn lower_bib_bool(
        value: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        let parsed = (!value.is_negative())
            .then(|| value.scalar_token())
            .flatten()
            .as_ref()
            .and_then(|t| match t.text() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            });
        if parsed.is_none() {
            diagnostics.push(Diagnostic::invalid_bibliography_property(
                name,
                "`true` or `false`",
                value.origin(),
            ));
        }
        parsed
    }

    fn lower_settings_bool_value(
        value: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        let parsed = (!value.is_negative())
            .then(|| value.scalar_token())
            .flatten()
            .as_ref()
            .and_then(|t| match t.text() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            });
        if parsed.is_none() {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name,
                "`true` or `false`",
                value.origin(),
            ));
        }
        parsed
    }

    fn lower_non_empty_settings_string(
        value: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        let text = Self::lower_any_settings_string(value.clone(), name, diagnostics)?;
        if text.is_empty() {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name,
                "a non-empty string",
                value.origin(),
            ));
            None
        } else {
            Some(text)
        }
    }

    fn lower_any_settings_string(
        value: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        let Some(token) = value
            .scalar_token()
            .filter(|t| !value.is_negative() && t.kind() == syntax::SyntaxKind::StringLiteral)
        else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name,
                "a string literal",
                value.origin(),
            ));
            return None;
        };
        let span = SourceSpan::from_range(token.text_range());
        match Self::decode_string_literal(token.text(), span) {
            Ok((text, _)) => Some(text),
            Err(diag) => {
                diagnostics.push(diag);
                None
            }
        }
    }

    fn lower_chapter_level(
        value: syntax::Expression,
        name: &str,
        in_settings: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<u8> {
        let parsed = (!value.is_negative())
            .then(|| value.scalar_token())
            .flatten()
            .filter(|t| t.kind() == syntax::SyntaxKind::IntegerLiteral)
            .and_then(|t| t.text().parse::<u8>().ok())
            .filter(|&v| (1..=9).contains(&v));
        if parsed.is_none() {
            let expected = "an integer heading level from `1` to `9`";
            if in_settings {
                diagnostics.push(Diagnostic::invalid_settings_property(
                    name,
                    expected,
                    value.origin(),
                ));
            } else {
                diagnostics.push(Diagnostic::invalid_caption_argument(
                    name,
                    expected,
                    value.origin(),
                ));
            }
        }
        parsed
    }

    fn lower_positive_u32(
        value: syntax::Expression,
        name: &str,
        in_settings: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<u32> {
        let parsed = (!value.is_negative())
            .then(|| value.scalar_token())
            .flatten()
            .filter(|t| t.kind() == syntax::SyntaxKind::IntegerLiteral)
            .and_then(|t| t.text().parse::<u32>().ok())
            .filter(|&v| v >= 1);
        if parsed.is_none() {
            let expected = "a positive integer";
            if in_settings {
                diagnostics.push(Diagnostic::invalid_settings_property(
                    name,
                    expected,
                    value.origin(),
                ));
            } else {
                diagnostics.push(Diagnostic::invalid_caption_argument(
                    name,
                    expected,
                    value.origin(),
                ));
            }
        }
        parsed
    }

    fn lower_nonnegative_bib_length(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        const EXPECTED: &str =
            "a non-negative length in `pt`, `mm`, `cm`, or `in` up to 31680 twips";
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            diagnostics.push(Diagnostic::invalid_bibliography_property(
                name, EXPECTED, origin,
            ));
            return None;
        }
        let Some(token) = expression
            .scalar_token()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
        else {
            diagnostics.push(Diagnostic::invalid_bibliography_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        let Some((number, unit)) = Self::split_absolute_length(token.text()) else {
            diagnostics.push(Diagnostic::invalid_bibliography_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        let Some((numerator, denominator)) = Self::parse_nonnegative_decimal(number) else {
            diagnostics.push(Diagnostic::invalid_bibliography_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        let Some(twips) = Self::length_to_nonnegative_twips(numerator, denominator, unit) else {
            diagnostics.push(Diagnostic::invalid_bibliography_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        if twips > 31_680 {
            diagnostics.push(Diagnostic::invalid_bibliography_property(
                name, EXPECTED, origin,
            ));
            return None;
        }
        Some(Length::new(numerator, denominator, unit))
    }

    fn lower_paragraph_style_reference_in_module(
        value: syntax::Expression,
        module_id: ModuleId,
        style_names: StyleNames<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphStyleId> {
        let origin = value.origin();
        let Some(tokens) = value.qualified_name() else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                "style",
                "a paragraph style reference such as `styles.caption`",
                origin,
            ));
            return None;
        };
        let parts: Vec<&str> = tokens.iter().map(syntax::SyntaxToken::text).collect();
        let reference = parts.join(".");
        match parts.as_slice() {
            ["styles", name] => {
                if let Some(id) = style_names.paragraphs.get(&(module_id, (*name).to_owned())) {
                    return Some(*id);
                }
                if style_names
                    .characters
                    .contains_key(&(module_id, (*name).to_owned()))
                {
                    diagnostics.push(Diagnostic::wrong_style_kind(
                        name,
                        "character",
                        "paragraph",
                        origin,
                    ));
                } else {
                    diagnostics.push(Diagnostic::unknown_style(name, origin));
                }
                None
            }
            [alias, "styles", name] => {
                let target_mod = style_names
                    .graph
                    .and_then(|g| g.module(module_id).import_target(alias));
                let Some(target_mod) = target_mod else {
                    diagnostics.push(Diagnostic::unknown_import_alias(alias, origin));
                    return None;
                };
                if let Some(id) = style_names
                    .paragraphs
                    .get(&(target_mod, (*name).to_owned()))
                {
                    return Some(*id);
                }
                if style_names
                    .characters
                    .contains_key(&(target_mod, (*name).to_owned()))
                {
                    diagnostics.push(Diagnostic::wrong_style_kind(
                        &reference,
                        "character",
                        "paragraph",
                        origin,
                    ));
                } else {
                    diagnostics.push(Diagnostic::unknown_style(&reference, origin));
                }
                None
            }
            _ => {
                diagnostics.push(Diagnostic::invalid_settings_property(
                    "style",
                    "a paragraph style reference such as `styles.caption`",
                    origin,
                ));
                None
            }
        }
    }
}
