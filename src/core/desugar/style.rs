use super::*;

impl SurfaceDesugar {
    pub(super) fn lower_styles(
        declarations: Vec<syntax::Style>,
        has_theme: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (StyleCatalog, IndexMap<String, ParagraphStyleId>) {
        let mut styles = Vec::new();
        let mut names = IndexMap::new();
        for declaration in declarations {
            let origin = declaration.origin();
            let Some(name_token) = declaration.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed style declaration has no name",
                    origin,
                ));
                continue;
            };
            let name = name_token.text().to_owned();
            if names.contains_key(&name) {
                diagnostics.push(Diagnostic::duplicate_style(&name, origin));
                continue;
            }
            let Some(kind_token) = declaration.kind_token() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed style declaration has no kind",
                    origin,
                ));
                continue;
            };
            if kind_token.text() != "paragraph" {
                diagnostics.push(Diagnostic::unsupported_style_kind(
                    kind_token.text(),
                    SourceSpan::from_range(kind_token.text_range()),
                ));
                continue;
            }
            match Self::lower_paragraph_style(declaration, name.clone(), has_theme) {
                Ok(style) => {
                    let id = ParagraphStyleId::from_index(styles.len());
                    names.insert(name, id);
                    styles.push(style);
                }
                Err(mut errors) => diagnostics.append(&mut errors),
            }
        }
        (StyleCatalog::new(styles), names)
    }
    pub(super) fn lower_paragraph_style(
        declaration: syntax::Style,
        name: String,
        has_theme: bool,
    ) -> Result<ParagraphStyle, Vec<Diagnostic>> {
        let origin = declaration.origin();
        let mut based_on = ParagraphStyleBase::Normal;
        let mut font = FontProperties::default();
        let mut color = None;
        let mut alignment = None;
        let mut spacing_before = None;
        let mut spacing_after = None;
        let mut keep_with_next = None;
        let mut keep_together = None;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();

        for property in declaration.properties() {
            let property_origin = property.origin();
            let Some(name_token) = property.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed style property has no name",
                    property_origin,
                ));
                continue;
            };
            let property_name = name_token.text();
            if seen.insert(property_name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_style_property(
                    property_name,
                    property_origin,
                ));
                continue;
            }
            let Some(value) = property.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed style property has no value",
                    property_origin,
                ));
                continue;
            };
            match property_name {
            "based_on" => {
                if Self::qualified_name(&value).as_deref() == Some("word.styles.normal") {
                    based_on = ParagraphStyleBase::Normal;
                } else {
                    diagnostics.push(Diagnostic::invalid_style_property(
                        "based_on",
                        "`word.styles.normal` in this capability slice",
                        value.origin(),
                    ));
                }
            }
            "font" => {
                font = Self::lower_style_font(value, has_theme, &mut diagnostics);
            }
            "color" => {
                color = Self::lower_style_color(value, has_theme, &mut diagnostics);
            }
            "alignment" => {
                alignment = Self::lower_style_alignment(value, &mut diagnostics);
            }
            "spacing" => {
                let (before, after) =
                    Self::lower_style_spacing(value, &mut diagnostics);
                spacing_before = before;
                spacing_after = after;
            }
            "keep_with_next" => {
                keep_with_next =
                    Self::lower_style_boolean(value, property_name, &mut diagnostics);
            }
            "keep_together" => {
                keep_together =
                    Self::lower_style_boolean(value, property_name, &mut diagnostics);
            }
            unsupported => diagnostics.push(Diagnostic::invalid_style_property(
                unsupported,
                "`based_on`, `font`, `color`, `alignment`, `spacing`, `keep_with_next`, or `keep_together`",
                property_origin,
            )),
        }
        }

        if diagnostics.is_empty() {
            Ok(ParagraphStyle::new(
                name,
                based_on,
                ParagraphStyleProperties::new(
                    font,
                    color,
                    alignment,
                    spacing_before,
                    spacing_after,
                    keep_with_next,
                    keep_together,
                ),
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }
    pub(super) fn lower_style_alignment(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphAlignment> {
        let alignment = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::Identifier)
            .and_then(|token| match token.text() {
                "left" => Some(ParagraphAlignment::Left),
                "center" => Some(ParagraphAlignment::Center),
                "right" => Some(ParagraphAlignment::Right),
                "justified" => Some(ParagraphAlignment::Justified),
                _ => None,
            });
        if alignment.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "alignment",
                "`left`, `center`, `right`, or `justified`",
                expression.origin(),
            ));
        }
        alignment
    }
    pub(super) fn lower_style_spacing(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (Option<Length>, Option<Length>) {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_style_property(
                "spacing",
                "`(before: <length>, after: <length>)`",
                origin,
            ));
            return (None, None);
        };
        let mut before = None;
        let mut after = None;
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed spacing field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("spacing.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_style_property(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed spacing field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "before" => before = Self::lower_style_length(value, &qualified, diagnostics),
                "after" => after = Self::lower_style_length(value, &qualified, diagnostics),
                unsupported => diagnostics.push(Diagnostic::invalid_style_property(
                    &format!("spacing.{unsupported}"),
                    "`before` or `after`",
                    field_origin,
                )),
            }
        }
        (before, after)
    }
    pub(super) fn lower_style_length(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Length> {
        let origin = expression.origin();
        let length = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
            .and_then(|token| {
                let raw = token.text().to_owned();
                let (number, unit) = Self::split_absolute_length(&raw)?;
                let (numerator, denominator) = Self::parse_positive_decimal(number)?;
                Self::length_to_twips(numerator, denominator, unit)?;
                Some(Length::new(numerator, denominator, unit))
            });
        if length.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                name,
                "a positive absolute `pt`, `mm`, `cm`, or `in` length representable in twips",
                origin,
            ));
        }
        length
    }
    pub(super) fn lower_style_boolean(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        let value = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::Identifier)
            .and_then(|token| match token.text() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                name,
                "`true` or `false`",
                expression.origin(),
            ));
        }
        value
    }
    pub(super) fn qualified_name(expression: &syntax::Expression) -> Option<String> {
        expression.qualified_name().map(|tokens| {
            tokens
                .into_iter()
                .map(|token| token.text().to_owned())
                .collect::<Vec<_>>()
                .join(".")
        })
    }
}
