use super::font::{FontDiagnosticTarget, FontPropertyAccumulator};
use super::paragraph::DiagnosticReporter;
use super::*;
use crate::core::BuiltinParagraphStyleOverride;

impl SurfaceDesugar {
    pub(super) fn lower_styles(
        declarations: Vec<syntax::Style>,
        has_theme: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (StyleCatalog, StyleNameCatalog) {
        let mut normal: Option<BuiltinParagraphStyleOverride> = None;
        let mut headings: [Option<BuiltinParagraphStyleOverride>; 9] =
            std::array::from_fn(|_| None);
        let mut styles = Vec::new();
        let mut character_styles = Vec::new();
        let mut paragraph_names = IndexMap::new();
        let mut character_names = IndexMap::new();
        for declaration in declarations {
            let origin = declaration.origin();
            let Some(kind_token) = declaration.kind_token() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed style declaration has no kind",
                    origin,
                ));
                continue;
            };
            let kind_span = SourceSpan::from_range(kind_token.text_range());
            if let Some((qualified, target_span)) = declaration.qualified_name() {
                match kind_token.text() {
                    "paragraph" => {}
                    "character" => {
                        diagnostics.push(Diagnostic::invalid_style_property(
                            &qualified,
                            "kind `paragraph` for built-in Word styles",
                            kind_span,
                        ));
                        continue;
                    }
                    unsupported => {
                        diagnostics
                            .push(Diagnostic::unsupported_style_kind(unsupported, kind_span));
                        continue;
                    }
                }
                match Self::parse_builtin_paragraph_style_target(&qualified) {
                    Some(None) => {
                        if normal.is_some() {
                            diagnostics.push(Diagnostic::duplicate_style(&qualified, origin));
                            continue;
                        }
                        match Self::lower_paragraph_style_properties(declaration, has_theme, false)
                        {
                            Ok((_, properties)) => {
                                normal =
                                    Some(BuiltinParagraphStyleOverride::new(properties, origin));
                            }
                            Err(mut errors) => diagnostics.append(&mut errors),
                        }
                    }
                    Some(Some(heading_index)) => {
                        if headings[heading_index].is_some() {
                            diagnostics.push(Diagnostic::duplicate_style(&qualified, origin));
                            continue;
                        }
                        match Self::lower_paragraph_style_properties(declaration, has_theme, true) {
                            Ok((_, properties)) => {
                                headings[heading_index] =
                                    Some(BuiltinParagraphStyleOverride::new(properties, origin));
                            }
                            Err(mut errors) => diagnostics.append(&mut errors),
                        }
                    }
                    None => {
                        diagnostics.push(Diagnostic::unknown_style(&qualified, target_span));
                    }
                }
                continue;
            }
            let Some(name_token) = declaration.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed style declaration has no name",
                    origin,
                ));
                continue;
            };
            let name = name_token.text().to_owned();
            match kind_token.text() {
                "paragraph" => {
                    if paragraph_names.contains_key(&name) {
                        diagnostics.push(Diagnostic::duplicate_style(&name, origin));
                        continue;
                    }
                    match Self::lower_paragraph_style(declaration, name.clone(), has_theme) {
                        Ok(style) => {
                            let id = ParagraphStyleId::from_index(styles.len());
                            paragraph_names.insert(name, id);
                            styles.push(style);
                        }
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                "character" => {
                    if character_names.contains_key(&name) {
                        diagnostics.push(Diagnostic::duplicate_style(&name, origin));
                        continue;
                    }
                    match Self::lower_character_style(declaration, name.clone(), has_theme) {
                        Ok(style) => {
                            let id = CharacterStyleId::from_index(character_styles.len());
                            character_names.insert(name, id);
                            character_styles.push(style);
                        }
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_style_kind(unsupported, kind_span));
                }
            }
        }
        (
            StyleCatalog::new(normal, headings, styles, character_styles),
            StyleNameCatalog {
                paragraphs: paragraph_names,
                characters: character_names,
            },
        )
    }

    /// Parses `word.styles.normal` (`Some(None)`) or `word.styles.heading1..=9` (`Some(Some(0..=8))`).
    fn parse_builtin_paragraph_style_target(qualified: &str) -> Option<Option<usize>> {
        let member = qualified.strip_prefix("word.styles.")?;
        if member == "normal" {
            return Some(None);
        }
        let level_text = member.strip_prefix("heading")?;
        if level_text.len() != 1 {
            return None;
        }
        let digit = level_text.as_bytes()[0];
        if (b'1'..=b'9').contains(&digit) {
            Some(Some((digit - b'1') as usize))
        } else {
            None
        }
    }
    pub(super) fn lower_character_style(
        declaration: syntax::Style,
        name: String,
        has_theme: bool,
    ) -> Result<CharacterStyle, Vec<Diagnostic>> {
        let origin = declaration.origin();
        let mut font = FontPropertyAccumulator::default();
        let mut color = None;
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
            let Some(value) = property.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed style property has no value",
                    property_origin,
                ));
                continue;
            };
            if FontPropertyAccumulator::is_field_name(property_name) {
                font.apply_field(
                    property_name,
                    value,
                    property_origin,
                    "",
                    has_theme,
                    FontDiagnosticTarget::Style,
                    &mut diagnostics,
                );
                continue;
            }
            if seen.insert(property_name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_style_property(
                    property_name,
                    property_origin,
                ));
                continue;
            }
            match property_name {
                "font" => {
                    font.apply_record(
                        value,
                        has_theme,
                        FontDiagnosticTarget::Style,
                        &mut diagnostics,
                    );
                }
                "color" => {
                    color = Self::lower_style_color(value, has_theme, &mut diagnostics);
                }
                unsupported => diagnostics.push(Diagnostic::invalid_style_property(
                    unsupported,
                    "`font`, `color`, or a font property in a character style",
                    property_origin,
                )),
            }
        }
        let font = font.finish(origin, &mut diagnostics);

        if diagnostics.is_empty() {
            Ok(CharacterStyle::new(
                name,
                CharacterStyleProperties::new(font, color),
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }
    pub(super) fn lower_paragraph_style(
        declaration: syntax::Style,
        name: String,
        has_theme: bool,
    ) -> Result<ParagraphStyle, Vec<Diagnostic>> {
        let origin = declaration.origin();
        let (based_on, properties) =
            Self::lower_paragraph_style_properties(declaration, has_theme, true)?;
        Ok(ParagraphStyle::new(name, based_on, properties, origin))
    }

    fn lower_paragraph_style_properties(
        declaration: syntax::Style,
        has_theme: bool,
        allow_based_on: bool,
    ) -> Result<(ParagraphStyleBase, ParagraphStyleProperties), Vec<Diagnostic>> {
        let reporter = DiagnosticReporter::Style;
        let mut based_on = ParagraphStyleBase::Normal;
        let mut font = FontProperties::default();
        let mut color = None;
        let mut alignment = None;
        let mut direction = None;
        let mut text_direction = None;
        let mut outline_level = None;
        let mut indentation = ParagraphIndentation::default();
        let mut spacing = ParagraphSpacing::default();
        let mut keep_with_next = None;
        let mut keep_together = None;
        let mut widow_control = None;
        let mut page_break_before = None;
        let mut snap_to_grid = None;
        let mut line_numbering = None;
        let mut hyphenation = None;
        let mut auto_space_latin_asian = None;
        let mut auto_space_asian_numbers = None;
        let mut kinsoku = None;
        let mut overflow_punctuation = None;
        let mut top_line_punctuation = None;
        let mut word_wrap = None;
        let mut adjust_right_indent = None;
        let mut contextual_spacing = None;
        let mut text_alignment = None;
        let mut borders = ParagraphBorders::default();
        let mut shading = None;
        let mut tabs = Vec::new();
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
                if !allow_based_on {
                    diagnostics.push(Diagnostic::invalid_style_property(
                        "based_on",
                        "omitted on built-in root style `word.styles.normal`",
                        value.origin(),
                    ));
                } else if Self::qualified_name(&value).as_deref() == Some("word.styles.normal") {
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
                alignment = Self::lower_paragraph_alignment(value, reporter, &mut diagnostics);
            }
            "direction" => {
                direction = Self::lower_paragraph_direction(value, reporter, &mut diagnostics);
            }
            "text_direction" => {
                text_direction =
                    Self::lower_paragraph_text_direction(value, reporter, &mut diagnostics);
            }
            "outline_level" => {
                outline_level =
                    Self::lower_paragraph_outline_level(value, reporter, &mut diagnostics);
            }
            "indentation" => {
                indentation = Self::lower_paragraph_indentation(value, reporter, &mut diagnostics);
            }
            "spacing" => {
                spacing = Self::lower_paragraph_spacing(value, reporter, &mut diagnostics);
            }
            "keep_with_next" => {
                keep_with_next =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "keep_together" => {
                keep_together =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "widow_control" => {
                widow_control =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "page_break_before" => {
                page_break_before =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "snap_to_grid" => {
                snap_to_grid =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "line_numbering" => {
                line_numbering =
                    Self::lower_paragraph_line_numbering(value, reporter, &mut diagnostics);
            }
            "hyphenation" => {
                hyphenation =
                    Self::lower_paragraph_hyphenation(value, reporter, &mut diagnostics);
            }
            "auto_space_latin_asian" => {
                auto_space_latin_asian =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "auto_space_asian_numbers" => {
                auto_space_asian_numbers =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "kinsoku" => {
                kinsoku =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "overflow_punctuation" => {
                overflow_punctuation =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "top_line_punctuation" => {
                top_line_punctuation =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "word_wrap" => {
                word_wrap =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "adjust_right_indent" => {
                adjust_right_indent =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "contextual_spacing" => {
                contextual_spacing =
                    Self::lower_paragraph_boolean(value, property_name, reporter, &mut diagnostics);
            }
            "text_alignment" => {
                text_alignment =
                    Self::lower_paragraph_text_alignment(value, reporter, &mut diagnostics);
            }
            "borders" => {
                borders = Self::lower_paragraph_borders(value, reporter, &mut diagnostics);
            }
            "shading" => {
                shading = Self::lower_paragraph_shading(value, reporter, &mut diagnostics);
            }
            "tabs" => tabs = Self::lower_paragraph_tabs(value, reporter, &mut diagnostics),
            unsupported => diagnostics.push(Diagnostic::invalid_style_property(
                unsupported,
                "`based_on`, `font`, `color`, `alignment`, `direction`, `text_direction`, `outline_level`, `indentation`, `spacing`, `keep_with_next`, `keep_together`, `widow_control`, `page_break_before`, `snap_to_grid`, `line_numbering`, `hyphenation`, `auto_space_latin_asian`, `auto_space_asian_numbers`, `kinsoku`, `overflow_punctuation`, `top_line_punctuation`, `word_wrap`, `adjust_right_indent`, `contextual_spacing`, `text_alignment`, `borders`, `shading`, or `tabs`",
                property_origin,
            )),
        }
        }

        if diagnostics.is_empty() {
            Ok((
                based_on,
                ParagraphStyleProperties::new(
                    font,
                    color,
                    ParagraphFormat::new(
                        alignment,
                        direction,
                        text_direction,
                        outline_level,
                        indentation,
                        spacing,
                        ParagraphPagination::new(
                            keep_with_next,
                            keep_together,
                            widow_control,
                            page_break_before,
                        ),
                        ParagraphTypography::new((
                            snap_to_grid,
                            line_numbering,
                            hyphenation,
                            auto_space_latin_asian,
                            auto_space_asian_numbers,
                            kinsoku,
                            overflow_punctuation,
                            top_line_punctuation,
                            word_wrap,
                            adjust_right_indent,
                            contextual_spacing,
                            text_alignment,
                        )),
                        borders,
                        shading,
                        tabs,
                    ),
                ),
            ))
        } else {
            Err(diagnostics)
        }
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
