use super::*;

pub(super) const MAX_LIST_DEPTH: usize = 9;

impl SurfaceDesugar<'_> {
    pub(super) fn lower_numberings(
        graph: Option<&ModuleGraph>,
        declarations: Vec<(ModuleId, syntax::Numbering)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (NumberingCatalog, IndexMap<(ModuleId, String), NumberingId>) {
        let mut definitions = Vec::new();
        let mut names = IndexMap::<(ModuleId, String), NumberingId>::new();
        let mut seen_names = IndexMap::<(ModuleId, String), ()>::new();
        let mut seen_heading_in_module = IndexMap::<ModuleId, ()>::new();
        let mut heading_candidates = Vec::<(ModuleId, NumberingId, SourceSpan)>::new();

        for (module_id, declaration) in declarations {
            let file_id = module_id.raw();
            let origin = declaration.origin().with_file_id(file_id);
            let Some(name_token) = declaration.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed numbering declaration has no name",
                    origin,
                ));
                continue;
            };
            let name = name_token.text().to_owned();
            let name_span = SourceSpan::from_range(name_token.text_range()).with_file_id(file_id);
            let key = (module_id, name.clone());
            if seen_names.insert(key.clone(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_numbering(&name, name_span));
                continue;
            }
            let before = diagnostics.len();
            let lowered = Self::lower_numbering_declaration(declaration, name.clone(), diagnostics);
            ModuleGraph::stamp_diagnostics(diagnostics, before, module_id);
            if let Some(definition) = lowered {
                let id = NumberingId::from_index(definitions.len());
                let (def_name, apply_to_headings, levels, def_origin) = definition.into_parts();
                let def_origin = def_origin.with_file_id(file_id);
                if apply_to_headings {
                    if seen_heading_in_module.insert(module_id, ()).is_some() {
                        diagnostics.push(Diagnostic::duplicate_heading_numbering(def_origin));
                        continue;
                    }
                    heading_candidates.push((module_id, id, def_origin));
                }
                names.insert(key, id);
                definitions.push(NumberingDefinition::new(
                    def_name,
                    apply_to_headings,
                    levels,
                    def_origin,
                ));
            }
        }

        let heading_numbering = Self::resolve_singleton(
            graph,
            "numbering (apply_to_headings)",
            heading_candidates,
            diagnostics,
        );
        (NumberingCatalog::new(definitions, heading_numbering), names)
    }

    fn lower_numbering_declaration(
        declaration: syntax::Numbering,
        name: String,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<NumberingDefinition> {
        let origin = declaration.origin();
        let diagnostics_before = diagnostics.len();
        let mut levels_expr = None;
        let mut apply_to_headings = false;
        let mut seen = IndexMap::<String, ()>::new();

        for property in declaration.properties() {
            let property_origin = property.origin();
            let Some(name_token) = property.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed numbering property has no name",
                    property_origin,
                ));
                continue;
            };
            let property_name = name_token.text();
            let Some(value) = property.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed numbering property has no value",
                    property_origin,
                ));
                continue;
            };
            if seen.insert(property_name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_numbering_property(
                    property_name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
                continue;
            }
            match property_name {
                "levels" => levels_expr = Some(value),
                "apply_to_headings" => {
                    if let Some(flag) =
                        Self::lower_numbering_boolean(value, "apply_to_headings", diagnostics)
                    {
                        apply_to_headings = flag;
                    }
                }
                unsupported => diagnostics.push(Diagnostic::unsupported_numbering_property(
                    unsupported,
                    SourceSpan::from_range(name_token.text_range()),
                )),
            }
        }

        let levels = match levels_expr {
            Some(expression) => Self::lower_numbering_levels(expression, diagnostics),
            None => {
                diagnostics.push(Diagnostic::invalid_numbering_property(
                    "levels",
                    "a non-empty list of 1 to 9 level records",
                    origin,
                ));
                None
            }
        };

        if diagnostics.len() != diagnostics_before {
            return None;
        }
        Some(NumberingDefinition::new(
            name,
            apply_to_headings,
            levels?,
            origin,
        ))
    }

    fn lower_numbering_levels(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Vec<NumberingLevelSpec>> {
        let origin = expression.origin();
        let Some(list) = (!expression.is_negative())
            .then(|| expression.list())
            .flatten()
        else {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                "levels",
                "a list of 1 to 9 level records",
                origin,
            ));
            return None;
        };
        if list.comprehension().is_some() {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                "levels",
                "a literal list of 1 to 9 level records",
                origin,
            ));
            return None;
        }
        let items = list.items().collect::<Vec<_>>();
        if items.is_empty() || items.len() > MAX_LIST_DEPTH {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                "levels",
                "between 1 and 9 level records",
                origin,
            ));
            return None;
        }
        let diagnostics_before = diagnostics.len();
        let mut levels = Vec::with_capacity(items.len());
        for (level_index, item) in items.into_iter().enumerate() {
            if let Some(level) = Self::lower_numbering_level(item, level_index, diagnostics) {
                levels.push(level);
            }
        }
        (diagnostics.len() == diagnostics_before).then_some(levels)
    }

    fn lower_numbering_level(
        expression: syntax::Expression,
        level_index: usize,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<NumberingLevelSpec> {
        let origin = expression.origin();
        let prefix = format!("levels[{level_index}]");
        let Some(record) = (!expression.is_negative())
            .then(|| expression.record())
            .flatten()
        else {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                &prefix,
                "a level record `{ format: ..., text: ..., start: ..., alignment: ..., suffix: ..., indent: ..., hanging: ..., restart: ... }`",
                origin,
            ));
            return None;
        };

        let mut format = None;
        let mut text = None;
        let mut start = None;
        let mut start_origin = None;
        let mut alignment = None;
        let mut suffix = None;
        let mut indent = None;
        let mut hanging = None;
        let mut restart = None;
        let mut seen = IndexMap::<String, ()>::new();
        let diagnostics_before = diagnostics.len();

        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed numbering level field has no name",
                    field_origin,
                ));
                continue;
            };
            let field_name = name_token.text();
            let qualified = format!("{prefix}.{field_name}");
            if seen.insert(field_name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_numbering_property(
                    &qualified,
                    SourceSpan::from_range(name_token.text_range()),
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed numbering level field has no value",
                    field_origin,
                ));
                continue;
            };
            match field_name {
                "format" => {
                    format = Self::lower_numbering_format(value, &qualified, diagnostics);
                }
                "text" => {
                    text =
                        Self::lower_numbering_text(value, level_index + 1, &qualified, diagnostics);
                }
                "start" => {
                    start_origin = Some(value.origin());
                    start = Self::lower_numbering_start(value, &qualified, diagnostics);
                }
                "alignment" => {
                    alignment = Self::lower_numbering_alignment(value, &qualified, diagnostics);
                }
                "suffix" => {
                    suffix = Self::lower_numbering_suffix(value, &qualified, diagnostics);
                }
                "indent" => {
                    indent = Self::lower_numbering_length(value, &qualified, diagnostics);
                }
                "hanging" => {
                    hanging = Self::lower_numbering_length(value, &qualified, diagnostics);
                }
                "restart" => {
                    restart =
                        Self::lower_numbering_restart(value, level_index, &qualified, diagnostics);
                }
                _ => diagnostics.push(Diagnostic::unsupported_numbering_property(
                    &qualified,
                    SourceSpan::from_range(name_token.text_range()),
                )),
            }
        }

        if !seen.contains_key("format") {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                &format!("{prefix}.format"),
                "a numbering format variant such as `.decimal`, `.bullet`, `.lower_roman`, or `.chinese_counting`",
                origin,
            ));
        }

        let format = format?;
        if format.is_unordered() && seen.contains_key("start") {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                &format!("{prefix}.start"),
                "omitted for `.bullet` and `.none` formats",
                start_origin.unwrap_or(origin),
            ));
        }

        if diagnostics.len() != diagnostics_before {
            return None;
        }

        Some(NumberingLevelSpec::new(NumberingLevelParts {
            format,
            text: text.unwrap_or_else(|| format.default_text(level_index)),
            start: start.unwrap_or(ListStart::ONE),
            alignment: alignment.unwrap_or_default(),
            suffix,
            indent,
            hanging,
            restart,
        }))
    }

    pub(super) fn lower_numbering_format_value(
        expression: &syntax::Expression,
    ) -> Option<NumberingFormat> {
        expression
            .dot_variant()
            .and_then(|token| NumberingFormat::parse_variant(token.text()))
    }

    pub(super) const NUMBERING_FORMAT_EXPECTED: &'static str = "one of `.bullet`, `.decimal`, `.decimal_zero`, `.lower_roman`, `.upper_roman`, `.lower_letter`, `.upper_letter`, `.chinese_counting`, `.chinese_counting_thousand`, `.chinese_legal`, `.ideograph_traditional`, `.ideograph_enclosed_circle`, or `.none`";

    fn lower_numbering_format(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<NumberingFormat> {
        let format = Self::lower_numbering_format_value(&expression);
        if format.is_none() {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                name,
                Self::NUMBERING_FORMAT_EXPECTED,
                expression.origin(),
            ));
        }
        format
    }

    fn lower_numbering_text(
        expression: syntax::Expression,
        max_level: usize,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        let origin = expression.origin();
        let Some(token) = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::StringLiteral)
        else {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                name,
                "a string literal",
                origin,
            ));
            return None;
        };
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, _) = match Self::decode_string_literal(token.text(), token_origin) {
            Ok(decoded) => decoded,
            Err(error) => {
                diagnostics.push(error);
                return None;
            }
        };
        if !NumberingLevelSpec::is_valid_text(&text, max_level) {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                name,
                &format!("a level template whose `%k` placeholders reference only levels `1..={max_level}`"),
                origin,
            ));
            return None;
        }
        Some(text)
    }

    fn lower_numbering_start(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ListStart> {
        let origin = expression.origin();
        let start = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
            .and_then(|token| token.text().parse::<u32>().ok())
            .and_then(ListStart::new);
        if start.is_none() {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                name,
                "a positive integer from 1 through 2147483647",
                origin,
            ));
        }
        start
    }

    fn lower_numbering_alignment(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<NumberingAlignment> {
        let alignment = expression
            .dot_variant()
            .and_then(|token| NumberingAlignment::parse_variant(token.text()));
        if alignment.is_none() {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                name,
                "`.left`, `.center`, or `.right`",
                expression.origin(),
            ));
        }
        alignment
    }

    fn lower_numbering_suffix(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<NumberingSuffix> {
        let suffix = expression
            .dot_variant()
            .and_then(|token| NumberingSuffix::parse_variant(token.text()));
        if suffix.is_none() {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                name,
                "`.tab`, `.space`, or `.nothing`",
                expression.origin(),
            ));
        }
        suffix
    }

    fn lower_numbering_length(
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
                let (number, unit) = Self::split_absolute_length(token.text())?;
                let (numerator, denominator) = Self::parse_nonnegative_decimal(number)?;
                let twips = Self::length_to_nonnegative_twips(numerator, denominator, unit)?;
                (twips <= 31_680).then_some(Length::new(numerator, denominator, unit))
            });
        if length.is_none() {
            diagnostics.push(Diagnostic::invalid_numbering_property(
                name,
                "a nonnegative absolute length in `pt`, `mm`, `cm`, or `in` no greater than 22in",
                origin,
            ));
        }
        length
    }

    fn lower_numbering_restart(
        expression: syntax::Expression,
        level_index: usize,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<NumberingRestart> {
        let origin = expression.origin();
        if !expression.is_negative()
            && let Some(token) = expression.scalar_token()
        {
            if token.kind() == syntax::SyntaxKind::Identifier && token.text() == "false" {
                return Some(NumberingRestart::Never);
            }
            if token.kind() == syntax::SyntaxKind::IntegerLiteral
                && let Ok(level) = token.text().parse::<u8>()
                && level >= 1
                && usize::from(level) <= level_index
            {
                return Some(NumberingRestart::AfterLevel(level));
            }
        }
        let expected = if level_index == 0 {
            "`false` (level 1 has no parent level to restart after)"
        } else {
            "`false` or a parent 1-based level integer smaller than this level"
        };
        diagnostics.push(Diagnostic::invalid_numbering_property(
            name, expected, origin,
        ));
        None
    }

    fn lower_numbering_boolean(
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
            diagnostics.push(Diagnostic::invalid_numbering_property(
                name,
                "`true` or `false`",
                origin,
            ));
        }
        value
    }
}
