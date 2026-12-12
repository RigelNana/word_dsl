use super::*;

#[derive(Clone, Copy)]
pub(super) enum FontDiagnosticTarget {
    Style,
    Span,
}

impl FontDiagnosticTarget {
    fn duplicate(self, name: &str, span: SourceSpan) -> Diagnostic {
        match self {
            Self::Style => Diagnostic::duplicate_style_property(name, span),
            Self::Span => Diagnostic::duplicate_span_argument(name, span),
        }
    }
}

#[derive(Default)]
pub(super) struct FontPropertyAccumulator {
    family: Option<FontFamilyPlan>,
    size: Option<FontSize>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<UnderlineStyle>,
    baseline: Option<BaselinePosition>,
    strikethrough: Option<bool>,
    emphasis_mark: Option<EmphasisMark>,
    scale: Option<FontScalePercent>,
    spacing: Option<CharSpacing>,
    position: Option<BaselineOffset>,
    double_strikethrough: Option<bool>,
    all_caps: Option<bool>,
    small_caps: Option<bool>,
    outline: Option<bool>,
    shadow: Option<bool>,
    emboss: Option<bool>,
    imprint: Option<bool>,
    hidden: Option<bool>,
    kerning: Option<Kerning>,
    underline_color: Option<UnderlineColor>,
    underline_color_origin: Option<SourceSpan>,
    highlight: Option<HighlightColor>,
    fit_width: Option<FitWidth>,
    double_strikethrough_origin: Option<SourceSpan>,
    imprint_origin: Option<SourceSpan>,
    position_origin: Option<SourceSpan>,
    seen: IndexMap<String, ()>,
}

impl FontPropertyAccumulator {
    pub(super) fn is_field_name(name: &str) -> bool {
        matches!(
            name,
            "family"
                | "size"
                | "bold"
                | "italic"
                | "underline"
                | "baseline"
                | "strikethrough"
                | "emphasis_mark"
                | "scale"
                | "spacing"
                | "position"
                | "double_strikethrough"
                | "all_caps"
                | "small_caps"
                | "outline"
                | "shadow"
                | "emboss"
                | "imprint"
                | "hidden"
                | "kerning"
                | "underline_color"
                | "highlight"
                | "fit_width"
        )
    }

    pub(super) fn has_any_field(&self) -> bool {
        !self.seen.is_empty()
    }

    pub(super) fn apply_record(
        &mut self,
        expression: syntax::Expression,
        has_theme: bool,
        duplicate_target: FontDiagnosticTarget,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font",
                "`{ family: ..., size: ..., bold: ..., italic: ..., underline: ..., baseline: ..., strikethrough: ..., emphasis_mark: ..., scale: ..., spacing: ..., position: ... }`",
                origin,
            ));
            return;
        };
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
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed font field has no value",
                    field_origin,
                ));
                continue;
            };
            if !self.apply_field(
                name,
                value,
                field_origin,
                "font.",
                has_theme,
                duplicate_target,
                diagnostics,
            ) {
                diagnostics.push(Diagnostic::invalid_style_property(
                    &format!("font.{name}"),
                    "`family`, `size`, `bold`, `italic`, `underline`, `baseline`, `strikethrough`, `emphasis_mark`, `scale`, `spacing`, `position`, `double_strikethrough`, `all_caps`, `small_caps`, `outline`, `shadow`, `emboss`, `imprint`, `hidden`, `kerning`, `underline_color`, `highlight`, or `fit_width`",
                    field_origin,
                ));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_field(
        &mut self,
        name: &str,
        value: syntax::Expression,
        field_origin: SourceSpan,
        prefix: &str,
        has_theme: bool,
        duplicate_target: FontDiagnosticTarget,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> bool {
        if !Self::is_field_name(name) {
            return false;
        }
        let qualified = format!("{prefix}{name}");
        if self.seen.insert(name.to_owned(), ()).is_some() {
            diagnostics.push(duplicate_target.duplicate(&qualified, field_origin));
            return true;
        }
        let diag_name = format!("font.{name}");
        match name {
            "family" => {
                self.family =
                    SurfaceDesugar::lower_style_font_family(value, has_theme, diagnostics);
            }
            "size" => self.size = SurfaceDesugar::lower_font_size(value, diagnostics),
            "bold" => {
                self.bold = SurfaceDesugar::lower_style_boolean(value, &diag_name, diagnostics)
            }
            "italic" => {
                self.italic = SurfaceDesugar::lower_style_boolean(value, &diag_name, diagnostics);
            }
            "underline" => {
                self.underline = SurfaceDesugar::lower_underline_style(value, diagnostics);
            }
            "baseline" => {
                self.baseline = SurfaceDesugar::lower_baseline_position(value, diagnostics);
            }
            "strikethrough" => {
                self.strikethrough =
                    SurfaceDesugar::lower_style_boolean(value, &diag_name, diagnostics);
            }
            "emphasis_mark" => {
                self.emphasis_mark = SurfaceDesugar::lower_emphasis_mark(value, diagnostics);
            }
            "scale" => self.scale = SurfaceDesugar::lower_font_scale(value, diagnostics),
            "spacing" => self.spacing = SurfaceDesugar::lower_char_spacing(value, diagnostics),
            "position" => {
                self.position = SurfaceDesugar::lower_baseline_offset(value, diagnostics);
                if self.position.is_some() {
                    self.position_origin = Some(field_origin);
                }
            }
            "double_strikethrough" => {
                self.double_strikethrough =
                    SurfaceDesugar::lower_style_boolean(value, &diag_name, diagnostics);
                if self.double_strikethrough.is_some() {
                    self.double_strikethrough_origin = Some(field_origin);
                }
            }
            "all_caps" => {
                self.all_caps = SurfaceDesugar::lower_style_boolean(value, &diag_name, diagnostics);
            }
            "small_caps" => {
                self.small_caps =
                    SurfaceDesugar::lower_style_boolean(value, &diag_name, diagnostics);
            }
            "outline" => {
                self.outline = SurfaceDesugar::lower_style_boolean(value, &diag_name, diagnostics);
            }
            "shadow" => {
                self.shadow = SurfaceDesugar::lower_style_boolean(value, &diag_name, diagnostics);
            }
            "emboss" => {
                self.emboss = SurfaceDesugar::lower_style_boolean(value, &diag_name, diagnostics);
            }
            "imprint" => {
                self.imprint = SurfaceDesugar::lower_style_boolean(value, &diag_name, diagnostics);
                if self.imprint.is_some() {
                    self.imprint_origin = Some(field_origin);
                }
            }
            "hidden" => {
                self.hidden = SurfaceDesugar::lower_style_boolean(value, &diag_name, diagnostics);
            }
            "kerning" => self.kerning = SurfaceDesugar::lower_kerning(value, diagnostics),
            "underline_color" => {
                self.underline_color = SurfaceDesugar::lower_underline_color(value, diagnostics);
                self.underline_color_origin = self.underline_color.map(|_| field_origin);
            }
            "highlight" => {
                self.highlight = SurfaceDesugar::lower_highlight_color(value, diagnostics);
            }
            "fit_width" => {
                self.fit_width = SurfaceDesugar::lower_fit_width(value, diagnostics);
            }
            _ => unreachable!("checked by Self::is_field_name"),
        }
        true
    }

    pub(super) fn finish(
        mut self,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> FontProperties {
        if self.underline.is_none()
            && let Some(origin) = self.underline_color_origin
        {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.underline_color",
                "only together with an `underline` value",
                origin,
            ));
            self.underline_color = None;
        }
        if self.strikethrough == Some(true) && self.double_strikethrough == Some(true) {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.double_strikethrough",
                "not together with `strikethrough: true`",
                self.double_strikethrough_origin.unwrap_or(origin),
            ));
            self.double_strikethrough = None;
        }
        if self.emboss == Some(true) && self.imprint == Some(true) {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.imprint",
                "not together with `emboss: true`",
                self.imprint_origin.unwrap_or(origin),
            ));
            self.imprint = None;
        }
        if matches!(
            self.baseline,
            Some(BaselinePosition::Superscript) | Some(BaselinePosition::Subscript)
        ) && self
            .position
            .is_some_and(|position| position.half_points() != 0)
        {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.position",
                "not together with `baseline: .superscript` or `baseline: .subscript`",
                self.position_origin.unwrap_or(origin),
            ));
            self.position = None;
        }
        FontProperties::new((
            self.family,
            self.size,
            self.bold,
            self.italic,
            self.underline,
            self.baseline,
            self.strikethrough,
            self.emphasis_mark,
            self.scale,
            self.spacing,
            self.position,
            self.double_strikethrough,
            self.all_caps,
            self.small_caps,
            self.outline,
            self.shadow,
            self.emboss,
            self.imprint,
            self.hidden,
            self.kerning,
            self.underline_color,
            self.highlight,
            self.fit_width,
        ))
    }
}

impl SurfaceDesugar<'_> {
    pub(super) fn lower_style_font(
        expression: syntax::Expression,
        has_theme: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> FontProperties {
        let origin = expression.origin();
        let mut accumulator = FontPropertyAccumulator::default();
        accumulator.apply_record(
            expression,
            has_theme,
            FontDiagnosticTarget::Style,
            diagnostics,
        );
        accumulator.finish(origin, diagnostics)
    }
    pub(super) fn lower_underline_style(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<UnderlineStyle> {
        Self::lower_style_variant(
            expression,
            "font.underline",
            "`.none`, `.single`, `.words`, `.double`, `.thick`, `.dotted`, `.dotted_heavy`, `.dash`, `.dashed_heavy`, `.dash_long`, `.dash_long_heavy`, `.dot_dash`, `.dash_dot_heavy`, `.dot_dot_dash`, `.dash_dot_dot_heavy`, `.wave`, `.wavy_heavy`, or `.wavy_double`",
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
        Self::lower_style_variant(
            expression,
            "font.baseline",
            "`.normal`, `.superscript`, or `.subscript`",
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
        Self::lower_style_variant(
            expression,
            "font.emphasis_mark",
            "`.none`, `.dot`, `.comma`, `.circle`, or `.under_dot`",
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
    pub(super) fn lower_style_variant<T>(
        expression: syntax::Expression,
        name: &str,
        expected: &str,
        parse: impl FnOnce(&str) -> Option<T>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<T> {
        let value = expression
            .dot_variant()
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
    ) -> Option<FontFamilyPlan> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            let intent =
                Self::lower_font_family_slot(expression, "font.family", has_theme, diagnostics)?;
            return FontFamilyPlan::new((
                Some(intent.clone()),
                Some(intent.clone()),
                Some(intent.clone()),
                Some(intent),
            ));
        };
        let mut ascii = None;
        let mut high_ansi = None;
        let mut east_asia = None;
        let mut complex_script = None;
        let mut had_error = false;
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed font family field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("font.family.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_style_property(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed font family field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "ascii" => {
                    ascii = Self::lower_font_family_slot(value, &qualified, has_theme, diagnostics);
                    had_error |= ascii.is_none();
                }
                "high_ansi" => {
                    high_ansi =
                        Self::lower_font_family_slot(value, &qualified, has_theme, diagnostics);
                    had_error |= high_ansi.is_none();
                }
                "east_asia" => {
                    east_asia =
                        Self::lower_font_family_slot(value, &qualified, has_theme, diagnostics);
                    had_error |= east_asia.is_none();
                }
                "complex_script" => {
                    complex_script =
                        Self::lower_font_family_slot(value, &qualified, has_theme, diagnostics);
                    had_error |= complex_script.is_none();
                }
                unsupported => {
                    had_error = true;
                    diagnostics.push(Diagnostic::invalid_style_property(
                        &format!("font.family.{unsupported}"),
                        "`ascii`, `high_ansi`, `east_asia`, or `complex_script`",
                        field_origin,
                    ));
                }
            }
        }
        match FontFamilyPlan::new((ascii, high_ansi, east_asia, complex_script)) {
            Some(plan) => Some(plan),
            None if had_error => None,
            None => {
                diagnostics.push(Diagnostic::invalid_style_property(
                    "font.family",
                    "a per-script record with at least one of `ascii`, `high_ansi`, `east_asia`, or `complex_script`",
                    origin,
                ));
                None
            }
        }
    }
    pub(super) fn lower_font_family_slot(
        expression: syntax::Expression,
        name: &str,
        has_theme: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<FontFamilyIntent> {
        const MAX_FAMILY_NAME_CHARACTERS: usize = 31;
        const EXPECTED: &str = "a non-empty string of at most 31 characters, `theme.fonts.major`, or `theme.fonts.minor`";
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
                EXPECTED
            };
            diagnostics.push(Diagnostic::invalid_style_property(
                name,
                expected,
                expression.origin(),
            ));
            return None;
        }
        let Some(token) = expression.scalar_token() else {
            diagnostics.push(Diagnostic::invalid_style_property(
                name,
                EXPECTED,
                expression.origin(),
            ));
            return None;
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral || expression.is_negative() {
            diagnostics.push(Diagnostic::invalid_style_property(
                name,
                EXPECTED,
                expression.origin(),
            ));
            return None;
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        match Self::decode_string_literal(token.text(), token_origin) {
            Ok((text, provenance))
                if !text.is_empty() && text.chars().count() <= MAX_FAMILY_NAME_CHARACTERS =>
            {
                Some(FontFamilyIntent::Literal(TextFragment::from_source(
                    text,
                    provenance,
                    token_origin,
                )))
            }
            Ok(_) => {
                diagnostics.push(Diagnostic::invalid_style_property(
                    name,
                    EXPECTED,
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
        const CHINESE_SIZES: [(&str, u16); 16] = [
            ("初号", 84),
            ("小初", 72),
            ("一号", 52),
            ("小一", 48),
            ("二号", 44),
            ("小二", 36),
            ("三号", 32),
            ("小三", 30),
            ("四号", 28),
            ("小四", 24),
            ("五号", 21),
            ("小五", 18),
            ("六号", 15),
            ("小六", 13),
            ("七号", 11),
            ("八号", 10),
        ];
        let origin = expression.origin();
        let size = if let Some(token) = expression.dot_variant() {
            CHINESE_SIZES
                .iter()
                .find(|(name, _)| *name == token.text())
                .map(|(_, half_points)| *half_points)
                .and_then(FontSize::from_half_points)
        } else {
            (!expression.is_negative())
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
                .and_then(FontSize::from_half_points)
        };
        if size.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.size",
                "a positive `pt` length from 1pt through 1638.5pt exactly representable in half-points, or a Chinese type size (`.初号` through `.八号`)",
                origin,
            ));
        }
        size
    }
    pub(super) fn lower_font_scale(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<FontScalePercent> {
        let origin = expression.origin();
        let scale = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
            .and_then(|token| token.text().strip_suffix('%').map(str::to_owned))
            .and_then(|number| number.parse::<u16>().ok())
            .and_then(FontScalePercent::from_percent);
        if scale.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.scale",
                "an exact integer percent from 1% through 600%",
                origin,
            ));
        }
        scale
    }
    pub(super) fn lower_char_spacing(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<CharSpacing> {
        let origin = expression.origin();
        let spacing = Self::parse_signed_pt_measure(&expression, 20)
            .and_then(|twips| i16::try_from(twips).ok())
            .and_then(CharSpacing::from_twips);
        if spacing.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.spacing",
                "a signed `pt` length from -1584pt through 1584pt exactly representable in twips",
                origin,
            ));
        }
        spacing
    }
    pub(super) fn lower_baseline_offset(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<BaselineOffset> {
        let origin = expression.origin();
        let position = Self::parse_signed_pt_measure(&expression, 2)
            .and_then(|half_points| i16::try_from(half_points).ok())
            .map(BaselineOffset::from_half_points);
        if position.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.position",
                "a signed `pt` length exactly representable in half-points",
                origin,
            ));
        }
        position
    }
    pub(super) fn parse_signed_pt_measure(
        expression: &syntax::Expression,
        factor: u128,
    ) -> Option<i32> {
        let token = expression.scalar_token()?;
        if token.kind() != syntax::SyntaxKind::LengthLiteral {
            return None;
        }
        let number = token.text().strip_suffix("pt")?;
        let (numerator, denominator) = Self::parse_unsigned_decimal(number)?;
        let scaled_numerator = numerator.checked_mul(factor)?;
        if scaled_numerator % denominator != 0 {
            return None;
        }
        let measure = scaled_numerator / denominator;
        let measure = i64::try_from(measure).ok()?;
        let measure = if expression.is_negative() {
            -measure
        } else {
            measure
        };
        i32::try_from(measure).ok()
    }
    pub(super) fn parse_nonnegative_pt_half_points(expression: &syntax::Expression) -> Option<u16> {
        if expression.is_negative() {
            return None;
        }
        let token = expression.scalar_token()?;
        if token.kind() != syntax::SyntaxKind::LengthLiteral {
            return None;
        }
        let number = token.text().strip_suffix("pt")?;
        let (numerator, denominator) = Self::parse_unsigned_decimal(number)?;
        let scaled_numerator = numerator.checked_mul(2)?;
        if scaled_numerator % denominator != 0 {
            return None;
        }
        u16::try_from(scaled_numerator / denominator).ok()
    }
    pub(super) fn lower_fit_width(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<FitWidth> {
        let origin = expression.origin();
        let fit_width = (!expression.is_negative()
            && expression.list().is_none()
            && expression.record().is_none())
        .then(|| expression.scalar_token())
        .flatten()
        .filter(|token| token.kind() == syntax::SyntaxKind::LengthLiteral)
        .and_then(|token| {
            let (number, unit) = Self::split_absolute_length(token.text())?;
            let (numerator, denominator) = Self::parse_positive_decimal(number)?;
            let twips = Self::length_to_twips(numerator, denominator, unit)?;
            FitWidth::from_twips(twips)
        });
        if fit_width.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.fit_width",
                "a positive length in `pt`, `mm`, `cm`, or `in` up to 31680 twips",
                origin,
            ));
        }
        fit_width
    }
    pub(super) fn lower_kerning(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Kerning> {
        let origin = expression.origin();
        let kerning =
            Self::parse_nonnegative_pt_half_points(&expression).and_then(Kerning::from_half_points);
        if kerning.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.kerning",
                "a nonnegative `pt` length from 0pt through 1638.5pt exactly representable in half-points",
                origin,
            ));
        }
        kerning
    }
    pub(super) fn lower_underline_color(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<UnderlineColor> {
        let origin = expression.origin();
        let color = if let Some(token) = expression.dot_variant() {
            (token.text() == "auto").then_some(UnderlineColor::Auto)
        } else {
            (!expression.is_negative())
                .then(|| expression.scalar_token())
                .flatten()
                .filter(|token| token.kind() == syntax::SyntaxKind::ColorLiteral)
                .and_then(|token| {
                    let raw = token.text();
                    (raw.len() == 7)
                        .then(|| u32::from_str_radix(&raw[1..], 16).ok())
                        .flatten()
                })
                .and_then(RgbColor::new)
                .map(UnderlineColor::Rgb)
        };
        if color.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "font.underline_color",
                "`.auto` or a `#RRGGBB` color",
                origin,
            ));
        }
        color
    }
    pub(super) fn lower_highlight_color(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<HighlightColor> {
        Self::lower_style_variant(
            expression,
            "font.highlight",
            "`.none`, `.black`, `.blue`, `.cyan`, `.green`, `.magenta`, `.red`, `.yellow`, `.white`, `.dark_blue`, `.dark_cyan`, `.dark_green`, `.dark_magenta`, `.dark_red`, `.dark_yellow`, `.dark_gray`, or `.light_gray`",
            |value| match value {
                "none" => Some(HighlightColor::None),
                "black" => Some(HighlightColor::Black),
                "blue" => Some(HighlightColor::Blue),
                "cyan" => Some(HighlightColor::Cyan),
                "green" => Some(HighlightColor::Green),
                "magenta" => Some(HighlightColor::Magenta),
                "red" => Some(HighlightColor::Red),
                "yellow" => Some(HighlightColor::Yellow),
                "white" => Some(HighlightColor::White),
                "dark_blue" => Some(HighlightColor::DarkBlue),
                "dark_cyan" => Some(HighlightColor::DarkCyan),
                "dark_green" => Some(HighlightColor::DarkGreen),
                "dark_magenta" => Some(HighlightColor::DarkMagenta),
                "dark_red" => Some(HighlightColor::DarkRed),
                "dark_yellow" => Some(HighlightColor::DarkYellow),
                "dark_gray" => Some(HighlightColor::DarkGray),
                "light_gray" => Some(HighlightColor::LightGray),
                _ => None,
            },
            diagnostics,
        )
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
