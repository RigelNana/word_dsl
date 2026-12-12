use super::*;

impl SurfaceDesugar<'_> {
    pub(super) fn lower_metadata(
        graph: Option<&ModuleGraph>,
        declarations: Vec<(ModuleId, syntax::Metadata)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Metadata> {
        let mut per_module = IndexMap::<ModuleId, Vec<syntax::Metadata>>::new();
        for (module_id, declaration) in declarations {
            per_module.entry(module_id).or_default().push(declaration);
        }
        let mut candidates = Vec::new();
        for (module_id, module_decls) in per_module {
            let mut iter = module_decls.into_iter();
            if let Some(declaration) = iter.next() {
                let origin = declaration.origin().with_file_id(module_id.raw());
                match Self::lower_metadata_declaration(declaration) {
                    Ok(metadata) => candidates.push((module_id, metadata, origin)),
                    Err(mut metadata_diagnostics) => {
                        ModuleGraph::stamp_diagnostics(&mut metadata_diagnostics, 0, module_id);
                        diagnostics.append(&mut metadata_diagnostics);
                    }
                }
            }
            for duplicate in iter {
                diagnostics.push(Diagnostic::duplicate_metadata(
                    duplicate.origin().with_file_id(module_id.raw()),
                ));
            }
        }
        Self::resolve_singleton(graph, "metadata", candidates, diagnostics)
    }
    pub(super) fn lower_metadata_declaration(
        declaration: syntax::Metadata,
    ) -> Result<Metadata, Vec<Diagnostic>> {
        let origin = declaration.origin();
        let mut title = None;
        let mut authors = None;
        let mut language = None;
        let mut title_seen = false;
        let mut authors_seen = false;
        let mut language_seen = false;
        let mut diagnostics = Vec::new();

        for property in declaration.properties() {
            let property_origin = property.origin();
            let Some(name_token) = property.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed metadata property has no name",
                    property_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = property.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed metadata property has no value",
                    property_origin,
                ));
                continue;
            };
            match name {
                "title" => {
                    if title_seen {
                        diagnostics.push(Diagnostic::duplicate_metadata_property(
                            name,
                            property_origin,
                        ));
                    } else {
                        title_seen = true;
                        match Self::lower_metadata_string(value, name) {
                            Ok((text, provenance, text_origin)) => {
                                title =
                                    Some(TextFragment::from_source(text, provenance, text_origin));
                            }
                            Err(diagnostic) => diagnostics.push(diagnostic),
                        }
                    }
                }
                "author" => {
                    if authors_seen {
                        diagnostics.push(Diagnostic::duplicate_metadata_property(
                            name,
                            property_origin,
                        ));
                    } else {
                        authors_seen = true;
                        match Self::lower_metadata_authors(value) {
                            Ok(values) => authors = Some(values),
                            Err(mut author_diagnostics) => {
                                diagnostics.append(&mut author_diagnostics);
                            }
                        }
                    }
                }
                "language" => {
                    if language_seen {
                        diagnostics.push(Diagnostic::duplicate_metadata_property(
                            name,
                            property_origin,
                        ));
                    } else {
                        language_seen = true;
                        match Self::lower_metadata_string(value, name) {
                            Ok((text, provenance, text_origin)) => {
                                if LanguageTag::is_well_formed(&text) {
                                    language = Some(LanguageTag::from_validated(
                                        text,
                                        provenance,
                                        text_origin,
                                    ));
                                } else {
                                    diagnostics.push(Diagnostic::invalid_metadata_property(
                                        name,
                                        "a well-formed BCP 47 language tag string",
                                        text_origin,
                                    ));
                                }
                            }
                            Err(diagnostic) => diagnostics.push(diagnostic),
                        }
                    }
                }
                _ => diagnostics.push(Diagnostic::unsupported_metadata_property(
                    name,
                    property_origin,
                )),
            }
        }

        if diagnostics.is_empty() {
            Ok(Metadata::new(
                title,
                authors.unwrap_or_default(),
                language,
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }
    pub(super) fn lower_metadata_authors(
        expression: syntax::Expression,
    ) -> Result<Vec<TextFragment>, Vec<Diagnostic>> {
        const EXPECTED: &str = "a non-empty list of non-empty strings";
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_metadata_property(
                "author", EXPECTED, origin,
            )]);
        };
        let mut authors = Vec::new();
        let mut diagnostics = Vec::new();
        for item in list.items() {
            let item_origin = item.origin();
            match Self::lower_metadata_string(item, "author") {
                Ok((text, provenance, text_origin)) if !text.trim().is_empty() => {
                    authors.push(TextFragment::from_source(text, provenance, text_origin));
                }
                Ok(_) => diagnostics.push(Diagnostic::invalid_metadata_property(
                    "author",
                    EXPECTED,
                    item_origin,
                )),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if authors.is_empty() && diagnostics.is_empty() {
            diagnostics.push(Diagnostic::invalid_metadata_property(
                "author",
                EXPECTED,
                list.origin(),
            ));
        }
        if diagnostics.is_empty() {
            Ok(authors)
        } else {
            Err(diagnostics)
        }
    }
    pub(super) fn lower_metadata_string(
        expression: syntax::Expression,
        name: &str,
    ) -> Result<(String, TextProvenance, SourceSpan), Diagnostic> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            return Err(Diagnostic::invalid_metadata_property(
                name, "a string", origin,
            ));
        }
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_metadata_property(
                name, "a string", origin,
            ));
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral {
            return Err(Diagnostic::invalid_metadata_property(
                name, "a string", origin,
            ));
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, provenance) = Self::decode_string_literal(token.text(), token_origin)?;
        Ok((text, provenance, token_origin))
    }
}
