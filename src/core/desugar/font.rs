use super::*;

impl SurfaceDesugar {
    pub(super) fn lower_style_font(
        expression: syntax::Expression,
        has_theme: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> FontProperties {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_style_property(
            "font",
            "`(family: ..., size: ..., bold: ..., italic: ..., underline: ..., baseline: ..., strikethrough: ..., emphasis_mark: ...)`",
            origin,
        ));
            return FontProperties::default();
        };
        let mut family = None;
        let mut size = None;
        let mut bold = None;
        let mut italic = None;
        let mut underline = None;
        let mut baseline = None;
        let mut strikethrough = None;
        let mut emphasis_mark = None;
        let mut seen = IndexMap::<String, ()>::new();

        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed font field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("font.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_style_property(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed font field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
            "family" => {
                family = Self::lower_style_font_family(value, has_theme, diagnostics);
            }
            "size" => size = Self::lower_font_size(value, diagnostics),
            "bold" => bold = Self::lower_style_boolean(value, &qualified, diagnostics),
            "italic" => italic = Self::lower_style_boolean(value, &qualified, diagnostics),
            "underline" => underline = Self::lower_underline_style(value, diagnostics),
            "baseline" => baseline = Self::lower_baseline_position(value, diagnostics),
            "strikethrough" => {
                strikethrough = Self::lower_style_boolean(value, &qualified, diagnostics);
            }
            "emphasis_mark" => {
                emphasis_mark = Self::lower_emphasis_mark(value, diagnostics);
            }
            unsupported => diagnostics.push(Diagnostic::invalid_style_property(
                &format!("font.{unsupported}"),
                "`family`, `size`, `bold`, `italic`, `underline`, `baseline`, `strikethrough`, or `emphasis_mark`",
                field_origin,
            )),
        }
        }
        FontProperties::new((
            family,
            size,
            bold,
            italic,
            underline,
            baseline,
            strikethrough,
            emphasis_mark,
        ))
    }
    pub(super) fn lower_underline_style(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<UnderlineStyle> {
        Self::lower_style_identifier(
            expression,
            "font.underline",
            "`none`, `single`, `words`, `double`, `thick`, `dotted`, `dotted_heavy`, `dash`, `dashed_heavy`, `dash_long`, `dash_long_heavy`, `dot_dash`, `dash_dot_heavy`, `dot_dot_dash`, `dash_dot_dot_heavy`, `wave`, `wavy_heavy`, or `wavy_double`",
            |value| match value {
                "none" => Some(UnderlineStyle::None),
                "single" => Some(UnderlineStyle::Single),
                "words" => Some(UnderlineStyle::Words),
                "double" => Some(UnderlineStyle::Double),
                "thick" => Some(UnderlineStyle::Thick),
                "dotted" => Some(UnderlineStyle::Dotted),
                "dotted_heavy" => Some(UnderlineStyle::DottedHeavy),
                "dash" => Some(UnderlineStyle::Dash),
                "dashed_heavy" => Some(UnderlineStyle::DashedHeavy),
                "dash_long" => Some(UnderlineStyle::DashLong),
                "dash_long_heavy" => Some(UnderlineStyle::DashLongHeavy),
                "dot_dash" => Some(UnderlineStyle::DotDash),
                "dash_dot_heavy" => Some(UnderlineStyle::DashDotHeavy),
                "dot_dot_dash" => Some(UnderlineStyle::DotDotDash),
                "dash_dot_dot_heavy" => Some(UnderlineStyle::DashDotDotHeavy),
                "wave" => Some(UnderlineStyle::Wave),
                "wavy_heavy" => Some(UnderlineStyle::WavyHeavy),
                "wavy_double" => Some(UnderlineStyle::WavyDouble),
                _ => None,
            },
            diagnostics,
        )
    }
    pub(super) fn lower_baseline_position(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<BaselinePosition> {
        Self::lower_style_identifier(
            expression,
            "font.baseline",
            "`normal`, `superscript`, or `subscript`",
            |value| match value {
                "normal" => Some(BaselinePosition::Normal),
                "superscript" => Some(BaselinePosition::Superscript),
                "subscript" => Some(BaselinePosition::Subscript),
                _ => None,
            },
            diagnostics,
        )
    }
    pub(super) fn lower_emphasis_mark(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<EmphasisMark> {
        Self::lower_style_identifier(
            expression,
            "font.emphasis_mark",
            "`none`, `dot`, `comma`, `circle`, or `under_dot`",
            |value| match value {
                "none" => Some(EmphasisMark::None),
                "dot" => Some(EmphasisMark::Dot),
                "comma" => Some(EmphasisMark::Comma),
                "circle" => Some(EmphasisMark::Circle),
                "under_dot" => Some(EmphasisMark::UnderDot),
                _ => None,
            },
            diagnostics,
        )
    }
    pub(super) fn lower_style_identifier<T>(
        expression: syntax::Expression,
        name: &str,
        expected: &str,
        parse: impl FnOnce(&str) -> Option<T>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<T> {
        let value = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::Identifier)
            .and_then(|token| parse(token.text()));
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                name,
                expected,
                expression.origin(),
            ));
        }
        value
    }
    pub(super) fn lower_style_font_family(
        expression: syntax::Expression,
        has_theme: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<FontFamilyIntent> {
        if let Some(reference) = Self::qualified_name(&expression) {
            let intent = match reference.as_str() {
                "theme.fonts.major" => Some(FontFamilyIntent::ThemeMajor),
                "theme.fonts.minor" => Some(FontFamilyIntent::ThemeMinor),
                _ => None,
            };
            if intent.is_some() && has_theme {
                return intent;
            }
            let expected = if intent.is_some() {
                "a theme font reference with a top-level `theme` declaration"
            } else {
                "a string, `theme.fonts.major`, or `theme.fonts.minor`"
            };
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.family",
                expected,
                expression.origin(),
            ));
            return None;
        }
        let Some(token) = expression.scalar_token() else {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.family",
                "a non-empty string, `theme.fonts.major`, or `theme.fonts.minor`",
                expression.origin(),
            ));
            return None;
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral || expression.is_negative() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.family",
                "a non-empty string, `theme.fonts.major`, or `theme.fonts.minor`",
                expression.origin(),
            ));
            return None;
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        match Self::decode_string_literal(token.text(), token_origin) {
            Ok((text, provenance)) if !text.is_empty() => Some(FontFamilyIntent::Literal(
                TextFragment::from_source(text, provenance, token_origin),
            )),
            Ok(_) => {
                diagnostics.push(Diagnostic::invalid_style_property(
                    "font.family",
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
    pub(super) fn lower_font_size(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<FontSize> {
        let origin = expression.origin();
        let size = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
            .and_then(|token| token.text().strip_suffix("pt").map(str::to_owned))
            .and_then(|number| Self::parse_positive_decimal(&number))
            .and_then(|(numerator, denominator)| {
                numerator
                    .checked_mul(2)
                    .filter(|half_points| half_points % denominator == 0)
                    .and_then(|half_points| u16::try_from(half_points / denominator).ok())
            })
            .and_then(FontSize::from_half_points);
        if size.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.size",
                "a positive `pt` length exactly representable in half-points",
                origin,
            ));
        }
        size
    }
    pub(super) fn lower_style_color(
        expression: syntax::Expression,
        has_theme: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ColorIntent> {
        if let Some(reference) = Self::qualified_name(&expression) {
            if reference == "theme.primary" && has_theme {
                return Some(ColorIntent::ThemePrimary);
            }
            diagnostics.push(Diagnostic::invalid_style_property(
                "color",
                if reference == "theme.primary" {
                    "`theme.primary` with a top-level `theme` declaration"
                } else {
                    "a `#RRGGBB` color or `theme.primary`"
                },
                expression.origin(),
            ));
            return None;
        }
        Self::lower_rgb_color(expression, "color", false, diagnostics).map(ColorIntent::Rgb)
    }
    pub(super) fn lower_rgb_color(
        expression: syntax::Expression,
        name: &str,
        theme_property: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<RgbColor> {
        let origin = expression.origin();
        let color = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::ColorLiteral)
            .and_then(|token| {
                let raw = token.text();
                (raw.len() == 7)
                    .then(|| u32::from_str_radix(&raw[1..], 16).ok())
                    .flatten()
            })
            .and_then(RgbColor::new);
        if color.is_none() {
            let diagnostic = if theme_property {
                Diagnostic::invalid_theme_property(name, "a `#RRGGBB` color", origin)
            } else {
                Diagnostic::invalid_style_property(name, "a `#RRGGBB` color", origin)
            };
            diagnostics.push(diagnostic);
        }
        color
    }
}
