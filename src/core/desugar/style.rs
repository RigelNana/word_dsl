use super::font::{FontDiagnosticTarget, FontPropertyAccumulator};
use super::paragraph::DiagnosticReporter;
use super::*;
use crate::core::BuiltinParagraphStyleOverride;

enum BuiltinParagraphStyleTarget {
    Normal,
    Heading(usize),
    Toc(usize),
}

impl SurfaceDesugar<'_> {
    pub(super) fn lower_styles(
        graph: Option<&ModuleGraph>,
        declarations: Vec<(ModuleId, syntax::Style)>,
        has_theme: bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (StyleCatalog, StyleNameCatalog) {
        let mut normal_candidates: Vec<(ModuleId, BuiltinParagraphStyleOverride, SourceSpan)> =
            Vec::new();
        let mut heading_candidates: [Vec<(ModuleId, BuiltinParagraphStyleOverride, SourceSpan)>;
            9] = std::array::from_fn(|_| Vec::new());
        let mut toc_candidates: [Vec<(ModuleId, BuiltinParagraphStyleOverride, SourceSpan)>; 9] =
            std::array::from_fn(|_| Vec::new());
        let mut seen_normal_in_module = IndexMap::<ModuleId, ()>::new();
        let mut seen_heading_in_module: [IndexMap<ModuleId, ()>; 9] =
            std::array::from_fn(|_| IndexMap::new());
        let mut seen_toc_in_module: [IndexMap<ModuleId, ()>; 9] =
            std::array::from_fn(|_| IndexMap::new());

        let mut styles = Vec::new();
        let mut character_styles = Vec::new();
        let mut paragraph_names = IndexMap::<(ModuleId, String), ParagraphStyleId>::new();
        let mut character_names = IndexMap::<(ModuleId, String), CharacterStyleId>::new();
        let mut seen_table_names = IndexMap::<(ModuleId, String), ()>::new();
        let mut pending_table_styles: Vec<(ModuleId, String, syntax::Style)> = Vec::new();
        let mut table_names = IndexMap::<(ModuleId, String), TableStyleId>::new();
        let mut table_definitions = Vec::<TableStyleDefinition>::new();
        let mut emitted_paragraph_display_names = IndexMap::<String, ()>::new();
        let mut emitted_character_display_names = IndexMap::<String, ()>::new();

        for (module_id, declaration) in declarations {
            let file_id = module_id.raw();
            let origin = declaration.origin().with_file_id(file_id);
            let Some(kind_token) = declaration.kind_token() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed style declaration has no kind",
                    origin,
                ));
                continue;
            };
            let kind_span = SourceSpan::from_range(kind_token.text_range()).with_file_id(file_id);
            if let Some((qualified, target_span)) = declaration.qualified_name() {
                let target_span = target_span.with_file_id(file_id);
                match kind_token.text() {
                    "paragraph" => {}
                    "character" | "table" => {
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
                    Some(BuiltinParagraphStyleTarget::Normal) => {
                        if seen_normal_in_module.insert(module_id, ()).is_some() {
                            diagnostics.push(Diagnostic::duplicate_style(&qualified, origin));
                            continue;
                        }
                        match Self::lower_paragraph_style_properties(declaration, has_theme, false)
                        {
                            Ok((_, properties)) => {
                                normal_candidates.push((
                                    module_id,
                                    BuiltinParagraphStyleOverride::new(properties, origin),
                                    origin,
                                ));
                            }
                            Err(mut errors) => {
                                ModuleGraph::stamp_diagnostics(&mut errors, 0, module_id);
                                diagnostics.append(&mut errors);
                            }
                        }
                    }
                    Some(BuiltinParagraphStyleTarget::Heading(heading_index)) => {
                        if seen_heading_in_module[heading_index]
                            .insert(module_id, ())
                            .is_some()
                        {
                            diagnostics.push(Diagnostic::duplicate_style(&qualified, origin));
                            continue;
                        }
                        match Self::lower_paragraph_style_properties(declaration, has_theme, true) {
                            Ok((_, properties)) => {
                                heading_candidates[heading_index].push((
                                    module_id,
                                    BuiltinParagraphStyleOverride::new(properties, origin),
                                    origin,
                                ));
                            }
                            Err(mut errors) => {
                                ModuleGraph::stamp_diagnostics(&mut errors, 0, module_id);
                                diagnostics.append(&mut errors);
                            }
                        }
                    }
                    Some(BuiltinParagraphStyleTarget::Toc(toc_index)) => {
                        if seen_toc_in_module[toc_index]
                            .insert(module_id, ())
                            .is_some()
                        {
                            diagnostics.push(Diagnostic::duplicate_style(&qualified, origin));
                            continue;
                        }
                        match Self::lower_paragraph_style_properties(declaration, has_theme, true) {
                            Ok((_, properties)) => {
                                toc_candidates[toc_index].push((
                                    module_id,
                                    BuiltinParagraphStyleOverride::new(properties, origin),
                                    origin,
                                ));
                            }
                            Err(mut errors) => {
                                ModuleGraph::stamp_diagnostics(&mut errors, 0, module_id);
                                diagnostics.append(&mut errors);
                            }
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
            let key = (module_id, name.clone());
            match kind_token.text() {
                "paragraph" => {
                    if paragraph_names.contains_key(&key) {
                        diagnostics.push(Diagnostic::duplicate_style(&name, origin));
                        continue;
                    }
                    let word_name = if emitted_paragraph_display_names.contains_key(&name) {
                        format!("{name}_{file_id}")
                    } else {
                        name.clone()
                    };
                    match Self::lower_paragraph_style(declaration, word_name.clone(), has_theme) {
                        Ok(style) => {
                            let id = ParagraphStyleId::from_index(styles.len());
                            paragraph_names.insert(key, id);
                            emitted_paragraph_display_names.insert(word_name, ());
                            styles.push(style);
                        }
                        Err(mut errors) => {
                            ModuleGraph::stamp_diagnostics(&mut errors, 0, module_id);
                            diagnostics.append(&mut errors);
                        }
                    }
                }
                "character" => {
                    if character_names.contains_key(&key) {
                        diagnostics.push(Diagnostic::duplicate_style(&name, origin));
                        continue;
                    }
                    let word_name = if emitted_character_display_names.contains_key(&name) {
                        format!("{name}_{file_id}")
                    } else {
                        name.clone()
                    };
                    match Self::lower_character_style(declaration, word_name.clone(), has_theme) {
                        Ok(style) => {
                            let id = CharacterStyleId::from_index(character_styles.len());
                            character_names.insert(key, id);
                            emitted_character_display_names.insert(word_name, ());
                            character_styles.push(style);
                        }
                        Err(mut errors) => {
                            ModuleGraph::stamp_diagnostics(&mut errors, 0, module_id);
                            diagnostics.append(&mut errors);
                        }
                    }
                }
                "table" => {
                    if seen_table_names.insert(key, ()).is_some() {
                        diagnostics.push(Diagnostic::duplicate_style(&name, origin));
                        continue;
                    }
                    pending_table_styles.push((module_id, name, declaration));
                }
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_style_kind(unsupported, kind_span));
                }
            }
        }

        for (module_id, name, declaration) in pending_table_styles {
            match Self::lower_table_style(
                declaration,
                graph,
                module_id,
                &paragraph_names,
                &character_names,
                &seen_table_names,
            ) {
                Ok(definition) => {
                    let id = TableStyleId::from_index(table_definitions.len());
                    table_names.insert((module_id, name), id);
                    table_definitions.push(definition);
                }
                Err(mut errors) => {
                    ModuleGraph::stamp_diagnostics(&mut errors, 0, module_id);
                    diagnostics.append(&mut errors);
                }
            }
        }

        let normal =
            Self::resolve_singleton(graph, "word.styles.normal", normal_candidates, diagnostics);
        let headings = std::array::from_fn(|index| {
            let candidates = std::mem::take(&mut heading_candidates[index]);
            let label = format!("word.styles.heading{}", index + 1);
            Self::resolve_singleton(graph, &label, candidates, diagnostics)
        });
        let tocs = std::array::from_fn(|index| {
            let candidates = std::mem::take(&mut toc_candidates[index]);
            let label = format!("word.styles.toc{}", index + 1);
            Self::resolve_singleton(graph, &label, candidates, diagnostics)
        });
        (
            StyleCatalog::new(normal, headings, tocs, styles, character_styles),
            StyleNameCatalog {
                paragraphs: paragraph_names,
                characters: character_names,
                tables: table_names,
                table_definitions,
            },
        )
    }

    /// Parses `word.styles.normal`, `word.styles.heading1..=9`, or `word.styles.toc1..=9`.
    fn parse_builtin_paragraph_style_target(
        qualified: &str,
    ) -> Option<BuiltinParagraphStyleTarget> {
        let member = qualified.strip_prefix("word.styles.")?;
        if member == "normal" {
            return Some(BuiltinParagraphStyleTarget::Normal);
        }
        if let Some(level_text) = member.strip_prefix("heading")
            && level_text.len() == 1
        {
            let digit = level_text.as_bytes()[0];
            if (b'1'..=b'9').contains(&digit) {
                return Some(BuiltinParagraphStyleTarget::Heading(
                    (digit - b'1') as usize,
                ));
            }
        }
        if let Some(level_text) = member.strip_prefix("toc")
            && level_text.len() == 1
        {
            let digit = level_text.as_bytes()[0];
            if (b'1'..=b'9').contains(&digit) {
                return Some(BuiltinParagraphStyleTarget::Toc((digit - b'1') as usize));
            }
        }
        None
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

    fn lower_table_style(
        declaration: syntax::Style,
        graph: Option<&ModuleGraph>,
        module_id: ModuleId,
        paragraph_names: &IndexMap<(ModuleId, String), ParagraphStyleId>,
        character_names: &IndexMap<(ModuleId, String), CharacterStyleId>,
        table_names: &IndexMap<(ModuleId, String), ()>,
    ) -> Result<TableStyleDefinition, Vec<Diagnostic>> {
        let reporter = DiagnosticReporter::TableStyle;
        let mut layout = None;
        let mut width = None;
        let mut alignment = None;
        let mut indent = None;
        let mut direction = None;
        let mut cell_spacing = None;
        let mut cell_margins = None;
        let mut borders = TableBorders::default();
        let mut shading = None;
        let mut header = TableSectionStyle::default();
        let mut row = TableSectionStyle::default();
        let mut zebra = None;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();

        for property in declaration.properties() {
            let property_origin = property.origin();
            let Some(name_token) = property.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table style property has no name",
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
                    "parsed table style property has no value",
                    property_origin,
                ));
                continue;
            };
            match property_name {
                "layout" => {
                    match Self::lower_table_layout_with_reporter(value, reporter) {
                        Ok(parsed) => layout = Some(parsed),
                        Err(error) => diagnostics.push(error),
                    }
                }
                "width" => {
                    match Self::lower_table_width_with_reporter(value, "width", reporter) {
                        Ok(parsed) => width = Some(parsed),
                        Err(error) => diagnostics.push(error),
                    }
                }
                "alignment" => {
                    alignment =
                        Self::lower_table_alignment_with_reporter(value, reporter, &mut diagnostics);
                }
                "indent" => {
                    indent = Self::lower_nonnegative_absolute_length(
                        value,
                        "indent",
                        reporter,
                        &mut diagnostics,
                    );
                }
                "direction" => {
                    direction =
                        Self::lower_table_direction_with_reporter(value, reporter, &mut diagnostics);
                }
                "cell_spacing" => {
                    cell_spacing = Self::lower_nonnegative_absolute_length(
                        value,
                        "cell_spacing",
                        reporter,
                        &mut diagnostics,
                    );
                }
                "cell_margins" => {
                    cell_margins = Self::lower_table_cell_margins_with_reporter(
                        value,
                        "cell_margins",
                        reporter,
                        &mut diagnostics,
                    );
                }
                "borders" => {
                    borders = Self::lower_table_borders_with_reporter(
                        value,
                        "borders",
                        reporter,
                        &mut diagnostics,
                    );
                }
                "shading" => {
                    shading = Self::lower_table_style_shading(value, "shading", &mut diagnostics);
                }
                "header" => {
                    header = Self::lower_table_style_section(
                        value,
                        "header",
                        graph,
                        module_id,
                        paragraph_names,
                        character_names,
                        table_names,
                        &mut diagnostics,
                    );
                }
                "row" => {
                    row = Self::lower_table_style_section(
                        value,
                        "row",
                        graph,
                        module_id,
                        paragraph_names,
                        character_names,
                        table_names,
                        &mut diagnostics,
                    );
                }
                "zebra" => {
                    zebra = Self::lower_table_style_zebra(value, &mut diagnostics);
                }
                unsupported => diagnostics.push(Diagnostic::invalid_style_property(
                    unsupported,
                    "`layout`, `width`, `alignment`, `indent`, `direction`, `cell_spacing`, `cell_margins`, `borders`, `shading`, `header`, `row`, or `zebra` in a table style",
                    property_origin,
                )),
            }
        }

        if diagnostics.is_empty() {
            Ok(TableStyleDefinition::new(
                layout,
                width,
                alignment,
                indent,
                direction,
                cell_spacing,
                cell_margins,
                borders,
                shading,
                header,
                row,
                zebra,
            ))
        } else {
            Err(diagnostics)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_table_style_section(
        expression: syntax::Expression,
        section_name: &str,
        graph: Option<&ModuleGraph>,
        module_id: ModuleId,
        paragraph_names: &IndexMap<(ModuleId, String), ParagraphStyleId>,
        character_names: &IndexMap<(ModuleId, String), CharacterStyleId>,
        table_names: &IndexMap<(ModuleId, String), ()>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> TableSectionStyle {
        let reporter = DiagnosticReporter::TableStyle;
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_style_property(
                section_name,
                "a record with `height`, `allow_split`, `margins`, `borders`, `shading`, `vertical_alignment`, `text_direction`, `wrap`, `fit_text`, or `paragraph_style`",
                origin,
            ));
            return TableSectionStyle::default();
        };

        let mut height = None;
        let mut allow_split = None;
        let mut margins = None;
        let mut borders = TableCellBorders::default();
        let mut shading = None;
        let mut vertical_alignment = None;
        let mut text_direction = None;
        let mut wrap = None;
        let mut fit_text = None;
        let mut paragraph_style = None;
        let mut seen = IndexMap::<String, ()>::new();

        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table style section field has no name",
                    field_origin,
                ));
                continue;
            };
            let field_name = name_token.text();
            let qualified = format!("{section_name}.{field_name}");
            if seen.insert(field_name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_style_property(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table style section field has no value",
                    field_origin,
                ));
                continue;
            };
            match field_name {
                "height" => {
                    height = Self::lower_table_row_height_with_reporter(
                        value,
                        &qualified,
                        reporter,
                        diagnostics,
                    );
                }
                "allow_split" => {
                    allow_split =
                        Self::lower_paragraph_boolean(value, &qualified, reporter, diagnostics);
                }
                "margins" => {
                    margins = Self::lower_table_cell_margins_with_reporter(
                        value,
                        &qualified,
                        reporter,
                        diagnostics,
                    );
                }
                "borders" => {
                    borders = Self::lower_table_cell_borders_with_reporter(
                        value,
                        &qualified,
                        reporter,
                        diagnostics,
                    );
                }
                "shading" => {
                    shading = Self::lower_table_style_shading(value, &qualified, diagnostics);
                }
                "vertical_alignment" => {
                    vertical_alignment = Self::lower_table_cell_vertical_alignment_with_reporter(
                        value,
                        &qualified,
                        reporter,
                        diagnostics,
                    );
                }
                "text_direction" => {
                    text_direction =
                        Self::lower_paragraph_text_direction(value, reporter, diagnostics);
                }
                "wrap" => {
                    wrap = Self::lower_paragraph_boolean(value, &qualified, reporter, diagnostics);
                }
                "fit_text" => {
                    fit_text =
                        Self::lower_paragraph_boolean(value, &qualified, reporter, diagnostics);
                }
                "paragraph_style" => {
                    paragraph_style = Self::resolve_table_style_paragraph_ref(
                        value,
                        &qualified,
                        graph,
                        module_id,
                        paragraph_names,
                        character_names,
                        table_names,
                        diagnostics,
                    );
                }
                _ => diagnostics.push(Diagnostic::invalid_style_property(
                    &qualified,
                    "`height`, `allow_split`, `margins`, `borders`, `shading`, `vertical_alignment`, `text_direction`, `wrap`, `fit_text`, or `paragraph_style`",
                    field_origin,
                )),
            }
        }

        TableSectionStyle::new(
            height,
            allow_split,
            margins,
            borders,
            shading,
            vertical_alignment,
            text_direction,
            wrap,
            fit_text,
            paragraph_style,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_table_style_paragraph_ref(
        value: syntax::Expression,
        qualified_property: &str,
        graph: Option<&ModuleGraph>,
        module_id: ModuleId,
        paragraph_names: &IndexMap<(ModuleId, String), ParagraphStyleId>,
        character_names: &IndexMap<(ModuleId, String), CharacterStyleId>,
        table_names: &IndexMap<(ModuleId, String), ()>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphStyleId> {
        const EXPECTED: &str = "a paragraph style reference such as `styles.tbl_cell`, or `.none`";
        let origin = value.origin();
        if let Some(variant) = Self::dot_variant_text(&value) {
            if variant == "none" {
                return None;
            }
            diagnostics.push(Diagnostic::invalid_style_property(
                qualified_property,
                EXPECTED,
                origin,
            ));
            return None;
        }
        let Some(reference) = Self::qualified_name(&value) else {
            diagnostics.push(Diagnostic::invalid_style_property(
                qualified_property,
                EXPECTED,
                origin,
            ));
            return None;
        };
        if reference == "word.styles.normal" || reference == "styles.normal" {
            return None;
        }
        let parts: Vec<&str> = reference.split('.').collect();
        match parts.as_slice() {
            ["styles", style_name] | ["word", "styles", style_name] => {
                if let Some(id) = paragraph_names.get(&(module_id, (*style_name).to_owned())) {
                    Some(*id)
                } else if character_names.contains_key(&(module_id, (*style_name).to_owned())) {
                    diagnostics.push(Diagnostic::wrong_style_kind(
                        style_name,
                        "character",
                        "paragraph",
                        origin,
                    ));
                    None
                } else if table_names.contains_key(&(module_id, (*style_name).to_owned())) {
                    diagnostics.push(Diagnostic::wrong_style_kind(
                        style_name,
                        "table",
                        "paragraph",
                        origin,
                    ));
                    None
                } else {
                    diagnostics.push(Diagnostic::unknown_style(style_name, origin));
                    None
                }
            }
            [alias, "styles", style_name] => {
                let target_mod = graph.and_then(|g| g.resolve_alias_in_scope(&[module_id], alias));
                let Some(target_mod) = target_mod else {
                    diagnostics.push(Diagnostic::unknown_import_alias(alias, origin));
                    return None;
                };
                if let Some(id) = paragraph_names.get(&(target_mod, (*style_name).to_owned())) {
                    Some(*id)
                } else if character_names.contains_key(&(target_mod, (*style_name).to_owned())) {
                    diagnostics.push(Diagnostic::wrong_style_kind(
                        &reference,
                        "character",
                        "paragraph",
                        origin,
                    ));
                    None
                } else if table_names.contains_key(&(target_mod, (*style_name).to_owned())) {
                    diagnostics.push(Diagnostic::wrong_style_kind(
                        &reference,
                        "table",
                        "paragraph",
                        origin,
                    ));
                    None
                } else {
                    diagnostics.push(Diagnostic::unknown_style(&reference, origin));
                    None
                }
            }
            _ => {
                diagnostics.push(Diagnostic::invalid_style_property(
                    qualified_property,
                    EXPECTED,
                    origin,
                ));
                None
            }
        }
    }

    fn lower_table_style_shading(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphShading> {
        let reporter = DiagnosticReporter::TableStyle;
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            if (!expression.is_negative())
                && expression
                    .scalar_token()
                    .is_some_and(|token| token.kind() == syntax::SyntaxKind::ColorLiteral)
            {
                return Self::lower_rgb_color(expression, name, false, diagnostics).map(|rgb| {
                    ParagraphShading::new(
                        Some(ParagraphColor::Rgb(rgb)),
                        None,
                        ShadingPattern::Clear,
                    )
                });
            }
            diagnostics.push(reporter.invalid(
                name,
                "a `#RRGGBB` color or `{ fill: <color>, color: <color>, pattern: .<kind> }` record",
                origin,
            ));
            return None;
        };
        let mut fill = None;
        let mut color = None;
        let mut pattern = None;
        let mut seen = IndexMap::<String, ()>::new();
        let diagnostics_before = diagnostics.len();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table shading field has no name",
                    field_origin,
                ));
                continue;
            };
            let field_name = name_token.text();
            let qualified = format!("{name}.{field_name}");
            if seen.insert(field_name.to_owned(), ()).is_some() {
                diagnostics.push(reporter.duplicate(&qualified, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table shading field has no value",
                    field_origin,
                ));
                continue;
            };
            match field_name {
                "fill" => {
                    fill = Self::lower_paragraph_color(value, &qualified, reporter, diagnostics);
                }
                "color" => {
                    color = Self::lower_paragraph_color(value, &qualified, reporter, diagnostics);
                }
                "pattern" => {
                    pattern = Self::lower_shading_pattern(value, &qualified, reporter, diagnostics);
                }
                _ => diagnostics.push(reporter.unsupported(&qualified, field_origin)),
            }
        }
        let pattern = match pattern {
            Some(pattern) => pattern,
            None if fill.is_some() => ShadingPattern::Clear,
            None => {
                if diagnostics.len() == diagnostics_before {
                    diagnostics.push(reporter.invalid(
                        name,
                        "a record with `fill` and/or `pattern`",
                        origin,
                    ));
                }
                return None;
            }
        };
        Some(ParagraphShading::new(fill, color, pattern))
    }

    fn lower_table_style_zebra(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableZebraStyle> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            return Self::lower_table_style_shading(expression, "zebra", diagnostics)
                .map(TableZebraStyle::even_only);
        };
        let has_odd_or_even = record.arguments().any(|field| {
            field
                .name()
                .is_some_and(|name| matches!(name.text(), "odd" | "even"))
        });
        if !has_odd_or_even {
            return Self::lower_table_style_shading(expression, "zebra", diagnostics)
                .map(TableZebraStyle::even_only);
        }
        let mut odd = None;
        let mut even = None;
        let mut seen = IndexMap::<String, ()>::new();
        let diagnostics_before = diagnostics.len();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table zebra field has no name",
                    field_origin,
                ));
                continue;
            };
            let field_name = name_token.text();
            let qualified = format!("zebra.{field_name}");
            if seen.insert(field_name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_style_property(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table zebra field has no value",
                    field_origin,
                ));
                continue;
            };
            match field_name {
                "odd" => {
                    odd = Self::lower_table_style_shading(value, &qualified, diagnostics);
                }
                "even" => {
                    even = Self::lower_table_style_shading(value, &qualified, diagnostics);
                }
                _ => diagnostics.push(Diagnostic::invalid_style_property(
                    &qualified,
                    "`odd` or `even`",
                    field_origin,
                )),
            }
        }
        if diagnostics.len() == diagnostics_before && odd.is_none() && even.is_none() {
            diagnostics.push(Diagnostic::invalid_style_property(
                "zebra",
                "at least one of `odd` or `even`",
                origin,
            ));
            return None;
        }
        Some(TableZebraStyle::new(odd, even))
    }
}
