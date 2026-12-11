use super::*;

impl SurfaceDesugar {
    pub(super) fn lower_settings(
        declarations: Vec<syntax::Settings>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<DocumentSettings> {
        let mut declarations = declarations.into_iter();
        let settings = declarations.next().and_then(|declaration| {
            match Self::lower_settings_declaration(declaration) {
                Ok(settings) => Some(settings),
                Err(mut settings_diagnostics) => {
                    diagnostics.append(&mut settings_diagnostics);
                    None
                }
            }
        });
        for duplicate in declarations {
            diagnostics.push(Diagnostic::duplicate_settings(duplicate.origin()));
        }
        settings
    }

    fn lower_settings_declaration(
        declaration: syntax::Settings,
    ) -> Result<DocumentSettings, Vec<Diagnostic>> {
        let origin = declaration.origin();
        let mut punctuation_compression = None;
        let mut punctuation_kerning = None;
        let mut east_asia_layout = None;
        let mut default_tab_stop = None;
        let mut latin_language = None;
        let mut east_asia_language = None;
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
                    punctuation_kerning =
                        Self::lower_settings_boolean(value, name, &mut diagnostics);
                }
                "east_asia_layout" => {
                    east_asia_layout = Self::lower_settings_boolean(value, name, &mut diagnostics);
                }
                "default_tab_stop" => {
                    default_tab_stop =
                        Self::lower_settings_positive_twips(value, name, &mut diagnostics);
                }
                "latin_language" => {
                    latin_language = Self::lower_settings_language(value, name, &mut diagnostics);
                }
                "east_asia_language" => {
                    east_asia_language =
                        Self::lower_settings_language(value, name, &mut diagnostics);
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
            Ok(DocumentSettings::new(
                punctuation_compression,
                punctuation_kerning,
                east_asia_layout,
                default_tab_stop,
                latin_language,
                east_asia_language,
                origin,
            ))
        } else {
            Err(diagnostics)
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
