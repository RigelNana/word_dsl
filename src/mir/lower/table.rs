use std::num::NonZeroUsize;

use crate::mir::{CellOccupancy, TableCellId, WordVerticalMerge};

use super::*;

struct PendingCell {
    content: Option<hir::InlineSequence>,
    row_span: NonZeroUsize,
    column_span: NonZeroUsize,
    grid_start: usize,
    origin: SourceSpan,
}

impl HirLower {
    pub(super) fn lower_table(
        table: hir::Table,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Table> {
        let (columns, header, rows, origin) = table.into_parts();
        let columns: Vec<_> = columns.into_iter().map(Self::lower_twips).collect();
        let width = columns
            .iter()
            .try_fold(0_u32, |total, column| total.checked_add(column.value()))
            .map(Twips::from_rounded)
            .expect("Surface validation guarantees a representable total table width");

        let has_header = header.is_some();
        let mut semantic_rows = Vec::with_capacity(rows.len() + usize::from(has_header));
        if let Some(header) = header {
            semantic_rows.push(header);
        }
        semantic_rows.extend(rows);
        if semantic_rows.is_empty() {
            diagnostics.push(Diagnostic::invalid_table_argument(
                "rows",
                "non-empty when no header is present",
                origin,
            ));
            return None;
        }

        let row_count = semantic_rows.len();
        let column_count = columns.len();
        let slot_count = match row_count.checked_mul(column_count) {
            Some(value) => value,
            None => {
                diagnostics.push(Diagnostic::invalid_table_span(
                    "the table occupancy grid is too large",
                    origin,
                ));
                return None;
            }
        };
        let mut occupancy = vec![None; slot_count];
        let mut pending = Vec::new();
        let mut row_origins = Vec::with_capacity(row_count);
        let diagnostic_start = diagnostics.len();

        for (row_index, row) in semantic_rows.into_iter().enumerate() {
            let (cells, row_origin) = row.into_parts();
            row_origins.push(row_origin);
            let source_cell_count = cells.len();
            let mut cursor = 0;
            let mut row_failed = false;

            for cell in cells {
                let (content, row_span, column_span, cell_origin) = cell.into_parts();
                let row_offset = row_index * column_count;
                let Some(grid_start) =
                    (cursor..column_count).find(|column| occupancy[row_offset + column].is_none())
                else {
                    diagnostics.push(Diagnostic::table_column_mismatch(
                        if row_index == 0 && has_header {
                            "header"
                        } else {
                            "row"
                        },
                        column_count,
                        source_cell_count,
                        row_origin,
                    ));
                    row_failed = true;
                    break;
                };

                let Some(row_end) = row_index.checked_add(row_span.get()) else {
                    diagnostics.push(Diagnostic::invalid_table_span(
                        "row_span overflows the table row index",
                        cell_origin,
                    ));
                    row_failed = true;
                    continue;
                };
                let Some(column_end) = grid_start.checked_add(column_span.get()) else {
                    diagnostics.push(Diagnostic::invalid_table_span(
                        "column_span overflows the table column index",
                        cell_origin,
                    ));
                    row_failed = true;
                    continue;
                };
                if row_end > row_count {
                    diagnostics.push(Diagnostic::invalid_table_span(
                        "row_span extends past the final table row",
                        cell_origin,
                    ));
                    row_failed = true;
                    continue;
                }
                if column_end > column_count {
                    diagnostics.push(Diagnostic::invalid_table_span(
                        "column_span extends past the final table column",
                        cell_origin,
                    ));
                    row_failed = true;
                    continue;
                }
                if (row_index..row_end).any(|row| {
                    (grid_start..column_end)
                        .any(|column| occupancy[row * column_count + column].is_some())
                }) {
                    diagnostics.push(Diagnostic::invalid_table_span(
                        "the requested rectangle intersects another cell",
                        cell_origin,
                    ));
                    row_failed = true;
                    continue;
                }

                let Some(raw_id) = u32::try_from(pending.len()).ok() else {
                    diagnostics.push(Diagnostic::invalid_table_span(
                        "the table contains too many cells",
                        cell_origin,
                    ));
                    row_failed = true;
                    continue;
                };
                let id = TableCellId::from_index(raw_id);
                for row in row_index..row_end {
                    for column in grid_start..column_end {
                        let value = match (row == row_index, column == grid_start) {
                            (true, true) => CellOccupancy::Start(id),
                            (true, false) => CellOccupancy::HorizontalContinuation(id),
                            (false, true) => CellOccupancy::VerticalContinuation(id),
                            (false, false) => CellOccupancy::BothContinuation(id),
                        };
                        occupancy[row * column_count + column] = Some(value);
                    }
                }
                pending.push(PendingCell {
                    content: Some(content),
                    row_span,
                    column_span,
                    grid_start,
                    origin: cell_origin,
                });
                cursor = column_end;
            }

            if !row_failed {
                let occupied = occupancy[row_index * column_count..(row_index + 1) * column_count]
                    .iter()
                    .filter(|slot| slot.is_some())
                    .count();
                if occupied != column_count {
                    diagnostics.push(Diagnostic::table_column_mismatch(
                        if row_index == 0 && has_header {
                            "header"
                        } else {
                            "row"
                        },
                        column_count,
                        occupied,
                        row_origin,
                    ));
                }
            }
        }

        if diagnostics.len() != diagnostic_start {
            return None;
        }
        let occupancy: Vec<_> = occupancy
            .into_iter()
            .map(|slot| slot.expect("validated table grid is completely occupied"))
            .collect();
        let normalized_rows = Self::lower_table_grid_rows(
            &columns,
            column_count,
            &occupancy,
            &row_origins,
            &mut pending,
        );
        let mut normalized_rows = normalized_rows.into_iter();
        let header = has_header.then(|| {
            normalized_rows
                .next()
                .expect("header row remains after normalization")
        });
        let rows = normalized_rows.collect();

        Some(Table::new(
            width,
            TableGrid::new(columns, row_count, occupancy),
            header,
            rows,
            origin,
        ))
    }

    fn lower_table_grid_rows(
        columns: &[Twips],
        column_count: usize,
        occupancy: &[CellOccupancy],
        row_origins: &[SourceSpan],
        pending: &mut [PendingCell],
    ) -> Vec<TableRow> {
        row_origins
            .iter()
            .enumerate()
            .map(|(row_index, row_origin)| {
                let mut cells = Vec::new();
                let mut column = 0;
                while column < column_count {
                    let occupancy = occupancy[row_index * column_count + column];
                    let (id, vertical_merge, content) = match occupancy {
                        CellOccupancy::Start(id) => {
                            let cell = &mut pending[id.index()];
                            let vertical_merge = if cell.row_span.get() > 1 {
                                WordVerticalMerge::Restart
                            } else {
                                WordVerticalMerge::None
                            };
                            (
                                id,
                                vertical_merge,
                                cell.content
                                    .take()
                                    .expect("a starting table cell owns its content"),
                            )
                        }
                        CellOccupancy::VerticalContinuation(id) => (
                            id,
                            WordVerticalMerge::Continue,
                            hir::InlineSequence::new(Vec::new()),
                        ),
                        CellOccupancy::HorizontalContinuation(_)
                        | CellOccupancy::BothContinuation(_) => {
                            unreachable!("table row iteration skips horizontal continuations")
                        }
                    };
                    let cell = &pending[id.index()];
                    debug_assert_eq!(cell.grid_start, column);
                    let grid_span = cell.column_span;
                    let width = columns[column..column + grid_span.get()]
                        .iter()
                        .try_fold(0_u32, |total, width| total.checked_add(width.value()))
                        .map(Twips::from_rounded)
                        .expect("a cell width is bounded by the validated table width");
                    let paragraph = Self::lower_paragraph(
                        content,
                        ParagraphProperties::default(),
                        cell.origin,
                        ParagraphSyntaxOrigin::TableCell,
                    );
                    cells.push(TableCell::new(
                        width,
                        grid_span,
                        vertical_merge,
                        paragraph,
                        cell.origin,
                    ));
                    column += grid_span.get();
                }
                TableRow::new(cells, *row_origin)
            })
            .collect()
    }
}
