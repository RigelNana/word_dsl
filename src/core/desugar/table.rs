use super::*;

impl SurfaceDesugar {
    pub(super) fn lower_table(table: syntax::Table) -> Result<Table, Vec<Diagnostic>> {
        let origin = table.origin();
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
        let column_count = parsed_columns.as_ref().map(Vec::len);

        let parsed_header = match header {
            Some(value) => match Self::lower_table_row(value, "header", column_count) {
                Ok(row) => Some(row),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => None,
        };

        let parsed_rows = match rows {
            Some(value) => match Self::lower_table_rows(value, column_count) {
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

        match (parsed_columns, parsed_rows, diagnostics.is_empty()) {
            (Some(columns), Some(rows), true) => {
                Ok(Table::new(columns, parsed_header, rows, origin))
            }
            _ => Err(diagnostics),
        }
    }
    pub(super) fn lower_table_columns(
        expression: syntax::Expression,
    ) -> Result<Vec<Length>, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                "columns",
                "a list of absolute lengths",
                origin,
            )]);
        };
        let list_origin = list.origin();
        let mut columns = Vec::new();
        let mut diagnostics = Vec::new();
        for item in list.items() {
            match Self::lower_length(item) {
                Ok(length) => columns.push(length),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if columns.is_empty() && diagnostics.is_empty() {
            diagnostics.push(Diagnostic::empty_table_columns(list_origin));
        }
        if diagnostics.is_empty() {
            let total = columns.iter().try_fold(0_u32, |total, length| {
                let (numerator, denominator, unit) = (*length).into_parts();
                let width = Self::length_to_twips(numerator, denominator, unit)?;
                total.checked_add(width)
            });
            if total.is_none() {
                diagnostics.push(Diagnostic::invalid_table_width(
                    "combined column widths overflow the Word table width",
                    list_origin,
                ));
            }
        }
        if diagnostics.is_empty() {
            Ok(columns)
        } else {
            Err(diagnostics)
        }
    }
    pub(super) fn lower_table_rows(
        expression: syntax::Expression,
        column_count: Option<usize>,
    ) -> Result<Vec<TableRow>, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                "rows",
                "a list of string lists",
                origin,
            )]);
        };
        let mut rows = Vec::new();
        let mut diagnostics = Vec::new();
        for row in list.items() {
            match Self::lower_table_row(row, "row", column_count) {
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
        column_count: Option<usize>,
    ) -> Result<TableRow, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                row_kind,
                "a list of strings",
                origin,
            )]);
        };
        let mut cells = Vec::new();
        let mut diagnostics = Vec::new();
        for cell in list.items() {
            match Self::lower_table_cell(cell, row_kind) {
                Ok(cell) => cells.push(cell),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if let Some(expected) = column_count
            && cells.len() != expected
        {
            diagnostics.push(Diagnostic::table_column_mismatch(
                row_kind,
                expected,
                cells.len(),
                list.origin(),
            ));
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
    ) -> Result<TableCell, Diagnostic> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() {
            return Err(Diagnostic::invalid_table_argument(
                row_kind,
                "a list containing only strings",
                origin,
            ));
        }
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_table_argument(
                row_kind,
                "a list containing only strings",
                origin,
            ));
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral {
            return Err(Diagnostic::invalid_table_argument(
                row_kind,
                "a list containing only strings",
                origin,
            ));
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, provenance) = Self::decode_string_literal(token.text(), token_origin)?;
        let mut content = InlineSequence::new();
        content.push(Inline::Text(TextFragment::from_source(
            text,
            provenance,
            token_origin,
        )));
        Ok(TableCell::new(content, origin))
    }
}
