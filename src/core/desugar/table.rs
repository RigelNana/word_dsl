use std::num::NonZeroUsize;

use super::*;

impl SurfaceDesugar {
    pub(super) fn lower_table(table: syntax::Table) -> Result<Table, Vec<Diagnostic>> {
        let origin = table.origin();
        let mut layout = None;
        let mut width = None;
        let mut columns = None;
        let mut header = None;
        let mut rows = None;
        let mut diagnostics = Vec::new();

        for argument in table.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let slot = match name {
                "layout" => &mut layout,
                "width" => &mut width,
                "columns" => &mut columns,
                "header" => &mut header,
                "rows" => &mut rows,
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_table_argument(
                        unsupported,
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
            };
            if slot.is_some() {
                diagnostics.push(Diagnostic::duplicate_table_argument(
                    name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
            } else {
                *slot = Some(value);
            }
        }

        let parsed_layout = match layout {
            Some(value) => match Self::lower_table_layout(value) {
                Ok(layout) => Some(layout),
                Err(error) => {
                    diagnostics.push(error);
                    None
                }
            },
            None => None,
        };
        let parsed_width = match width {
            Some(value) => match Self::lower_table_width(value, "width") {
                Ok(width) => Some(width),
                Err(error) => {
                    diagnostics.push(error);
                    None
                }
            },
            None => None,
        };
        let parsed_columns = match columns {
            Some(value) => match Self::lower_table_columns(value) {
                Ok(columns) => Some(columns),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_table_argument("columns", origin));
                None
            }
        };
        let parsed_header = match header {
            Some(value) => match Self::lower_table_row(value, "header") {
                Ok(row) => Some(row),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => None,
        };
        let parsed_rows = match rows {
            Some(value) => match Self::lower_table_rows(value) {
                Ok(rows) => Some(rows),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_table_argument("rows", origin));
                None
            }
        };

        if matches!(parsed_layout, Some(TableLayout::Fixed))
            && parsed_columns.as_ref().is_some_and(|columns| {
                columns
                    .iter()
                    .any(|column| matches!(column, TableWidth::Auto))
            })
        {
            diagnostics.push(Diagnostic::invalid_table_width_combination(
                "`layout: fixed` cannot contain `auto` columns",
                origin,
            ));
        }

        match (parsed_columns, parsed_rows, diagnostics.is_empty()) {
            (Some(columns), Some(rows), true) => Ok(Table::new(
                parsed_layout,
                parsed_width,
                columns,
                parsed_header,
                rows,
                origin,
            )),
            _ => Err(diagnostics),
        }
    }

    fn lower_table_layout(expression: syntax::Expression) -> Result<TableLayout, Diagnostic> {
        let origin = expression.origin();
        let value = expression
            .scalar_token()
            .filter(|token| {
                !expression.is_negative() && token.kind() == syntax::SyntaxKind::Identifier
            })
            .map(|token| token.text().to_owned());
        match value.as_deref() {
            Some("fixed") => Ok(TableLayout::Fixed),
            Some("autofit") => Ok(TableLayout::Autofit),
            _ => Err(Diagnostic::invalid_table_argument(
                "layout",
                "`fixed` or `autofit`",
                origin,
            )),
        }
    }

    fn lower_table_width(
        expression: syntax::Expression,
        name: &str,
    ) -> Result<TableWidth, Diagnostic> {
        let origin = expression.origin();
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_table_width_value(
                name,
                "<non-scalar>",
                origin,
            ));
        };
        let raw = token.text();
        let found = if expression.is_negative() {
            format!("-{raw}")
        } else {
            raw.to_owned()
        };
        if expression.is_negative() {
            return Err(Diagnostic::invalid_table_width_value(name, &found, origin));
        }
        if token.kind() == syntax::SyntaxKind::Identifier && raw == "auto" {
            return Ok(TableWidth::Auto);
        }
        if token.kind() != syntax::SyntaxKind::LengthLiteral {
            return Err(Diagnostic::invalid_table_width_value(name, &found, origin));
        }
        if let Some(number) = raw.strip_suffix('%') {
            let Some((numerator, denominator)) = Self::parse_positive_decimal(number) else {
                return Err(Diagnostic::invalid_table_width_value(name, raw, origin));
            };
            let representable = denominator
                .checked_mul(100)
                .is_some_and(|maximum| numerator <= maximum)
                && Self::round_scaled(numerator, denominator, 50, 1)
                    .is_some_and(|value| (1..=5_000).contains(&value));
            if !representable {
                return Err(Diagnostic::invalid_table_width_value(name, raw, origin));
            }
            return Ok(TableWidth::Percent {
                numerator,
                denominator,
            });
        }
        let Some((number, unit)) = Self::split_absolute_length(raw) else {
            return Err(Diagnostic::invalid_table_width_value(name, raw, origin));
        };
        let Some((numerator, denominator)) = Self::parse_positive_decimal(number) else {
            return Err(Diagnostic::invalid_table_width_value(name, raw, origin));
        };
        if Self::length_to_twips(numerator, denominator, unit).is_none() {
            return Err(Diagnostic::invalid_table_width_value(name, raw, origin));
        }
        Ok(TableWidth::Absolute(Length::new(
            numerator,
            denominator,
            unit,
        )))
    }

    pub(super) fn lower_table_columns(
        expression: syntax::Expression,
    ) -> Result<Vec<TableWidth>, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                "columns",
                "a list of `auto`, percentage, or absolute widths",
                origin,
            )]);
        };
        let list_origin = list.origin();
        let mut columns = Vec::new();
        let mut diagnostics = Vec::new();
        for (index, item) in list.items().enumerate() {
            match Self::lower_table_width(item, &format!("columns[{index}]")) {
                Ok(width) => columns.push(width),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if columns.is_empty() && diagnostics.is_empty() {
            diagnostics.push(Diagnostic::empty_table_columns(list_origin));
        }
        if diagnostics.is_empty() {
            Ok(columns)
        } else {
            Err(diagnostics)
        }
    }
    pub(super) fn lower_table_rows(
        expression: syntax::Expression,
    ) -> Result<Vec<TableRow>, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                "rows",
                "a list of table-cell lists",
                origin,
            )]);
        };
        let mut rows = Vec::new();
        let mut diagnostics = Vec::new();
        for row in list.items() {
            match Self::lower_table_row(row, "row") {
                Ok(row) => rows.push(row),
                Err(mut errors) => diagnostics.append(&mut errors),
            }
        }
        if diagnostics.is_empty() {
            Ok(rows)
        } else {
            Err(diagnostics)
        }
    }

    pub(super) fn lower_table_row(
        expression: syntax::Expression,
        row_kind: &str,
    ) -> Result<TableRow, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                row_kind,
                "a list of strings or table-cell records",
                origin,
            )]);
        };
        let mut cells = Vec::new();
        let mut diagnostics = Vec::new();
        for cell in list.items() {
            match Self::lower_table_cell(cell, row_kind) {
                Ok(cell) => cells.push(cell),
                Err(mut errors) => diagnostics.append(&mut errors),
            }
        }
        if diagnostics.is_empty() {
            Ok(TableRow::new(cells, origin))
        } else {
            Err(diagnostics)
        }
    }

    pub(super) fn lower_table_cell(
        expression: syntax::Expression,
        row_kind: &str,
    ) -> Result<TableCell, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            let content = Self::lower_table_cell_content(expression, row_kind)?;
            return Ok(TableCell::new(
                content,
                NonZeroUsize::MIN,
                NonZeroUsize::MIN,
                origin,
            ));
        };

        let mut content = None;
        let mut row_span = NonZeroUsize::MIN;
        let mut column_span = NonZeroUsize::MIN;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table-cell field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_table_cell_field(name, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table-cell field has no value",
                    field_origin,
                ));
                continue;
            };
            let qualified = format!("{row_kind}.{name}");
            match name {
                "content" => match Self::lower_table_cell_content(value, &qualified) {
                    Ok(value) => content = Some(value),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                "row_span" => match Self::lower_table_span(value, &qualified) {
                    Ok(value) => row_span = value,
                    Err(error) => diagnostics.push(error),
                },
                "column_span" => match Self::lower_table_span(value, &qualified) {
                    Ok(value) => column_span = value,
                    Err(error) => diagnostics.push(error),
                },
                _ => diagnostics.push(Diagnostic::invalid_table_argument(
                    &qualified,
                    "`content`, `row_span`, or `column_span`",
                    field_origin,
                )),
            }
        }
        if content.is_none() && !seen.contains_key("content") {
            diagnostics.push(Diagnostic::invalid_table_argument(
                &format!("{row_kind}.content"),
                "a required string",
                origin,
            ));
        }
        match (content, diagnostics.is_empty()) {
            (Some(content), true) => Ok(TableCell::new(content, row_span, column_span, origin)),
            _ => Err(diagnostics),
        }
    }

    fn lower_table_cell_content(
        expression: syntax::Expression,
        name: &str,
    ) -> Result<InlineSequence, Vec<Diagnostic>> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            return Err(vec![Diagnostic::invalid_table_argument(
                name, "a string", origin,
            )]);
        }
        let Some(token) = expression.scalar_token() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                name, "a string", origin,
            )]);
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral {
            return Err(vec![Diagnostic::invalid_table_argument(
                name, "a string", origin,
            )]);
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, provenance) =
            Self::decode_string_literal(token.text(), token_origin).map_err(|error| vec![error])?;
        let mut content = InlineSequence::new();
        content.push(Inline::Text(TextFragment::from_source(
            text,
            provenance,
            token_origin,
        )));
        Ok(content)
    }

    fn lower_table_span(
        expression: syntax::Expression,
        name: &str,
    ) -> Result<NonZeroUsize, Diagnostic> {
        let origin = expression.origin();
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_table_argument(
                name,
                "a positive integer",
                origin,
            ));
        };
        let value = (!expression.is_negative()
            && token.kind() == syntax::SyntaxKind::IntegerLiteral)
            .then(|| token.text().parse::<usize>().ok())
            .flatten()
            .and_then(NonZeroUsize::new);
        value.ok_or_else(|| Diagnostic::invalid_table_argument(name, "a positive integer", origin))
    }
}
