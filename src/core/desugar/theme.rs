use super::*;

impl SurfaceDesugar {
    pub(super) fn lower_theme(
        declarations: Vec<syntax::Theme>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Theme> {
        let mut declarations = declarations.into_iter();
        let theme =
            declarations.next().and_then(|declaration| {
                match Self::lower_theme_declaration(declaration) {
                    Ok(theme) => Some(theme),
                    Err(mut errors) => {
                        diagnostics.append(&mut errors);
                        None
                    }
                }
            });
        for duplicate in declarations {
            diagnostics.push(Diagnostic::duplicate_theme(duplicate.origin()));
        }
        theme
    }
    pub(super) fn lower_theme_declaration(
        declaration: syntax::Theme,
    ) -> Result<Theme, Vec<Diagnostic>> {
        let origin = declaration.origin();
        let mut major_font = None;
        let mut minor_font = None;
        let mut primary_color = None;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();

        for property in declaration.properties() {
            let property_origin = property.origin();
            let Some(name_token) = property.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed theme property has no name",
                    property_origin,
                ));
                continue;
            };
            let name = name_token.text();
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_theme_property(name, property_origin));
                continue;
            }
            let Some(value) = property.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed theme property has no value",
                    property_origin,
                ));
                continue;
            };
            match name {
                "primary" => {
                    primary_color = Self::lower_rgb_color(value, "primary", true, &mut diagnostics);
                }
                "fonts" => {
                    Self::lower_theme_fonts(
                        value,
                        &mut major_font,
                        &mut minor_font,
                        &mut diagnostics,
                    );
                }
                unsupported => diagnostics.push(Diagnostic::invalid_theme_property(
                    unsupported,
                    "`primary` or `fonts`",
                    property_origin,
                )),
            }
        }

        if primary_color.is_none() && !seen.contains_key("primary") {
            diagnostics.push(Diagnostic::invalid_theme_property(
                "primary",
                "present as a `#RRGGBB` color",
                origin,
            ));
        }
        if major_font.is_none() && !seen.contains_key("fonts") {
            diagnostics.push(Diagnostic::invalid_theme_property(
                "fonts",
                "present as `{ major: \"...\", minor: \"...\" }`",
                origin,
            ));
        }

        match (major_font, minor_font, primary_color) {
            (Some(major), Some(minor), Some(primary)) if diagnostics.is_empty() => Ok(Theme::new(
                major,
                minor,
                primary,
                RgbColor::new(0).expect("black is a valid RGB color"),
                origin,
            )),
            _ => Err(diagnostics),
        }
    }
    fn lower_theme_fonts(
        expression: syntax::Expression,
        major_font: &mut Option<TextFragment>,
        minor_font: &mut Option<TextFragment>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_theme_property(
                "fonts",
                "`{ major: \"...\", minor: \"...\" }`",
                origin,
            ));
            return;
        };
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed theme font field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified_name = format!("fonts.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_theme_property(
                    &qualified_name,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed theme font field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "major" => {
                    *major_font =
                        Self::lower_theme_font_literal(value, &qualified_name, diagnostics);
                }
                "minor" => {
                    *minor_font =
                        Self::lower_theme_font_literal(value, &qualified_name, diagnostics);
                }
                unsupported => diagnostics.push(Diagnostic::invalid_theme_property(
                    &format!("fonts.{unsupported}"),
                    "`major` or `minor`",
                    field_origin,
                )),
            }
        }
        if major_font.is_none() && !seen.contains_key("major") {
            diagnostics.push(Diagnostic::invalid_theme_property(
                "fonts.major",
                "present as a non-empty string",
                origin,
            ));
        }
        if minor_font.is_none() && !seen.contains_key("minor") {
            diagnostics.push(Diagnostic::invalid_theme_property(
                "fonts.minor",
                "present as a non-empty string",
                origin,
            ));
        }
    }
    pub(super) fn lower_theme_font_literal(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TextFragment> {
        let origin = expression.origin();
        let Some(token) = expression.scalar_token() else {
            diagnostics.push(Diagnostic::invalid_theme_property(
                name,
                "a non-empty string",
                origin,
            ));
            return None;
        };
        if expression.is_negative() || token.kind() != syntax::SyntaxKind::StringLiteral {
            diagnostics.push(Diagnostic::invalid_theme_property(
                name,
                "a non-empty string",
                origin,
            ));
            return None;
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        match Self::decode_string_literal(token.text(), token_origin) {
            Ok((text, provenance)) if !text.is_empty() => {
                Some(TextFragment::from_source(text, provenance, token_origin))
            }
            Ok(_) => {
                diagnostics.push(Diagnostic::invalid_theme_property(
                    name,
                    "a non-empty string",
                    token_origin,
                ));
                None
            }
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                None
            }
        }
    }
}
