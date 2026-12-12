use super::*;

impl SurfaceDesugar<'_> {
    pub(super) fn lower_settings(
        graph: Option<&ModuleGraph>,
        declarations: Vec<(ModuleId, syntax::Settings)>,
        style_names: StyleNames<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (
        Option<DocumentSettings>,
        CaptionSettings,
        Option<ParagraphStyleId>,
    ) {
        let mut per_module = IndexMap::<ModuleId, Vec<syntax::Settings>>::new();
        for (module_id, declaration) in declarations {
            per_module.entry(module_id).or_default().push(declaration);
        }
        let mut candidates = Vec::new();
        for (module_id, module_decls) in per_module {
            let mut iter = module_decls.into_iter();
            if let Some(declaration) = iter.next() {
                let origin = declaration.origin().with_file_id(module_id.raw());
                match Self::lower_settings_declaration(declaration, module_id, style_names) {
                    Ok(triple) => candidates.push((module_id, triple, origin)),
                    Err(mut settings_diagnostics) => {
                        ModuleGraph::stamp_diagnostics(&mut settings_diagnostics, 0, module_id);
                        diagnostics.append(&mut settings_diagnostics);
                    }
                }
            }
            for duplicate in iter {
                diagnostics.push(Diagnostic::duplicate_settings(
                    duplicate.origin().with_file_id(module_id.raw()),
                ));
            }
        }
        match Self::resolve_singleton(graph, "settings", candidates, diagnostics) {
            Some((doc_settings, caption_settings, prose_style)) => {
                (doc_settings, caption_settings, prose_style)
            }
            None => (None, CaptionSettings::default(), None),
        }
    }

    fn lower_settings_declaration(
        declaration: syntax::Settings,
        module_id: ModuleId,
        style_names: StyleNames<'_>,
    ) -> Result<
        (
            Option<DocumentSettings>,
            CaptionSettings,
            Option<ParagraphStyleId>,
        ),
        Vec<Diagnostic>,
    > {
        let origin = declaration.origin();
        let mut punctuation_compression = None;
        let mut punctuation_kerning = None;
        let mut east_asia_layout = None;
        let mut default_tab_stop = None;
        let mut latin_language = None;
        let mut east_asia_language = None;
        let mut math = None;
        let mut captions = CaptionSettings::default();
        let mut prose_style = None;
        let mut has_word_settings = false;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();

        for property in declaration.properties() {
            let property_origin = property.origin();
            let Some(name_token) = property.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed settings property has no name",
                    property_origin,
                ));
                continue;
            };
            let name = name_token.text();
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_settings_property(
                    name,
                    property_origin,
                ));
                continue;
            }
            let Some(value) = property.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed settings property has no value",
                    property_origin,
                ));
                continue;
            };
            match name {
                "punctuation_compression" => {
                    has_word_settings = true;
                    let variant = Self::dot_variant_text(&value);
                    punctuation_compression = variant.as_deref().and_then(|item| match item {
                        "none" => Some(PunctuationCompression::None),
                        "compress" => Some(PunctuationCompression::Compress),
                        "compress_and_kana" => Some(PunctuationCompression::CompressAndKana),
                        _ => None,
                    });
                    if punctuation_compression.is_none() {
                        diagnostics.push(Diagnostic::invalid_settings_property(
                            name,
                            "`.none`, `.compress`, or `.compress_and_kana`",
                            value.origin(),
                        ));
                    }
                }
                "punctuation_kerning" => {
                    has_word_settings = true;
                    punctuation_kerning =
                        Self::lower_settings_boolean(value, name, &mut diagnostics);
                }
                "east_asia_layout" => {
                    has_word_settings = true;
                    east_asia_layout = Self::lower_settings_boolean(value, name, &mut diagnostics);
                }
                "default_tab_stop" => {
                    has_word_settings = true;
                    default_tab_stop =
                        Self::lower_settings_positive_twips(value, name, &mut diagnostics);
                }
                "latin_language" => {
                    has_word_settings = true;
                    latin_language = Self::lower_settings_language(value, name, &mut diagnostics);
                }
                "east_asia_language" => {
                    has_word_settings = true;
                    east_asia_language =
                        Self::lower_settings_language(value, name, &mut diagnostics);
                }
                "math" => {
                    has_word_settings = true;
                    math = Self::lower_settings_math(value, &mut diagnostics);
                }
                "captions" => {
                    captions = Self::lower_settings_captions(
                        value,
                        module_id,
                        style_names,
                        &mut diagnostics,
                    );
                }
                "prose_style" => {
                    prose_style = Self::lower_settings_prose_style(
                        value,
                        module_id,
                        style_names,
                        &mut diagnostics,
                    );
                }
                _ => diagnostics.push(Diagnostic::unsupported_settings_property(
                    name,
                    property_origin,
                )),
            }
        }

        if seen.is_empty() {
            diagnostics.push(Diagnostic::invalid_settings_property(
                "settings",
                "a block with at least one settings property",
                origin,
            ));
        }

        if diagnostics.is_empty() {
            let doc_settings = has_word_settings.then(|| {
                DocumentSettings::new(
                    punctuation_compression,
                    punctuation_kerning,
                    east_asia_layout,
                    default_tab_stop,
                    latin_language,
                    east_asia_language,
                    math,
                    origin,
                )
            });
            Ok((doc_settings, captions, prose_style))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_settings_prose_style(
        value: syntax::Expression,
        module_id: ModuleId,
        style_names: StyleNames<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphStyleId> {
        let origin = value.origin();
        if let Some(variant) = Self::dot_variant_text(&value) {
            if variant == "none" {
                return None;
            }
            diagnostics.push(Diagnostic::invalid_settings_property(
                "prose_style",
                "a paragraph style reference such as `styles.body_cn`, or `.none`",
                origin,
            ));
            return None;
        }
        let Some(tokens) = value.qualified_name() else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                "prose_style",
                "a paragraph style reference such as `styles.body_cn`, or `.none`",
                origin,
            ));
            return None;
        };
        let parts: Vec<&str> = tokens.iter().map(syntax::SyntaxToken::text).collect();
        let reference = parts.join(".");
        match parts.as_slice() {
            ["word", "styles", "normal"] | ["styles", "normal"] => None,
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
                    "prose_style",
                    "a paragraph style reference such as `styles.body_cn`, or `.none`",
                    origin,
                ));
                None
            }
        }
    }

    fn lower_settings_boolean(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        let origin = expression.origin();
        let value = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .as_ref()
            .and_then(|token| match token.text() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name,
                "`true` or `false`",
                origin,
            ));
        }
        value
    }

    fn lower_settings_positive_twips(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        const EXPECTED: &str = "a positive length in `pt`, `mm`, `cm`, or `in` up to 31680 twips";
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name, EXPECTED, origin,
            ));
            return None;
        }
        let Some(token) = expression
            .scalar_token()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
        else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        let Some((number, unit)) = Self::split_absolute_length(token.text()) else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        let Some((numerator, denominator)) = Self::parse_positive_decimal(number) else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        let Some(twips) = Self::length_to_twips(numerator, denominator, unit) else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        if twips > 31_680 {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name, EXPECTED, origin,
            ));
            return None;
        }
        Some(Length::new(numerator, denominator, unit))
    }

    fn lower_settings_language(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<LanguageTag> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name,
                "a well-formed BCP 47 language tag string",
                origin,
            ));
            return None;
        }
        let Some(token) = expression
            .scalar_token()
            .filter(|token| token.kind() == syntax::SyntaxKind::StringLiteral)
        else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name,
                "a well-formed BCP 47 language tag string",
                origin,
            ));
            return None;
        };
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, provenance) = match Self::decode_string_literal(token.text(), token_origin) {
            Ok(decoded) => decoded,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                return None;
            }
        };
        if LanguageTag::is_well_formed(&text) {
            Some(LanguageTag::from_validated(text, provenance, token_origin))
        } else {
            diagnostics.push(Diagnostic::invalid_settings_property(
                name,
                "a well-formed BCP 47 language tag string",
                token_origin,
            ));
            None
        }
    }
}
