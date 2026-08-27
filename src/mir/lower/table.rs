use std::num::NonZeroUsize;

use crate::mir::{
    CellOccupancy, PercentFiftieths, TableCellId, WordTableLayout, WordTableWidth,
    WordVerticalMerge,
};

use super::*;

const MAX_TABLE_OCCUPANCY_SLOTS: usize = 1_000_000;

struct PendingCell {
    content: Option<Vec<hir::Block>>,
    format: hir::TableCellFormat,
    control: Option<hir::ContentControlProperties>,
    row_span: NonZeroUsize,
    column_span: NonZeroUsize,
    grid_start: usize,
    origin: SourceSpan,
}

impl HirLower {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_table(
        table: hir::Table,
        resource_by_asset: &[Option<ImageResourceId>],
        includes_headings: &mut bool,
        numbering: &mut NumberingCatalog,
        flows: &mut [Option<hir::Flow>],
        stories: &mut StoryArena,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Table> {
        let (layout, width, columns, format, header, rows, origin) = table.into_parts();
        let conversion_start = diagnostics.len();
        let columns: Vec<_> = columns
            .into_iter()
            .filter_map(|column| Self::lower_table_width(column, origin, diagnostics))
            .collect();
        let layout = layout
            .map(|layout| match layout {
                hir::TableLayout::Fixed => WordTableLayout::Fixed,
                hir::TableLayout::Autofit => WordTableLayout::Autofit,
            })
            .unwrap_or_else(|| {
                if columns
                    .iter()
                    .all(|column| matches!(column, WordTableWidth::Twips(_)))
                {
                    WordTableLayout::Fixed
                } else {
                    WordTableLayout::Autofit
                }
            });
        let width = match width {
            Some(width) => Self::lower_table_width(width, origin, diagnostics),
            None if columns
                .iter()
                .all(|column| matches!(column, WordTableWidth::Twips(_))) =>
            {
                match Self::combine_widths(&columns) {
                    Ok(Some(width)) => Some(width),
                    Ok(None) => unreachable!("all absolute columns have a combined width"),
                    Err(()) => {
                        diagnostics.push(Diagnostic::invalid_table_width_combination(
                            "combined column widths overflow the Word table width",
                            origin,
                        ));
                        None
                    }
                }
            }
            None => Some(WordTableWidth::Auto),
        };
        if diagnostics.len() != conversion_start {
            return None;
        }
        let width = width.expect("successful width conversion produces a table width");
        let format = Self::lower_table_format(format);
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
        if slot_count > MAX_TABLE_OCCUPANCY_SLOTS {
            diagnostics.push(Diagnostic::invalid_table_span(
                "the table occupancy grid exceeds 1,000,000 slots",
                origin,
            ));
            return None;
        }
        let mut occupancy = vec![None; slot_count];
        let mut pending = Vec::new();
        let mut row_origins = Vec::with_capacity(row_count);
        let mut row_controls = Vec::with_capacity(row_count);
        let mut row_formats = Vec::with_capacity(row_count);
        let grid_diagnostic_start = diagnostics.len();

        for (row_index, row) in semantic_rows.into_iter().enumerate() {
            let (cells, row_format, row_control, row_origin) = row.into_parts();
            row_formats.push(Self::lower_table_row_format(row_format));
            row_controls.push(row_control);
            row_origins.push(row_origin);
            let source_cell_count = cells.len();
            let mut cursor = 0;
            let mut row_failed = false;

            for cell in cells {
                let (content, row_span, column_span, format, control, cell_origin) =
                    cell.into_parts();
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
                    format,
                    control,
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

        if diagnostics.len() != grid_diagnostic_start {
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
            row_controls,
            row_formats,
            &mut pending,
            resource_by_asset,
            includes_headings,
            numbering,
            flows,
            stories,
            diagnostics,
        )?;
        let mut normalized_rows = normalized_rows.into_iter();
        let header = has_header.then(|| {
            normalized_rows
                .next()
                .expect("header row remains after normalization")
        });
        let rows = normalized_rows.collect();

        Some(Table::new(
            layout,
            width,
            TableGrid::new(columns, row_count, occupancy),
            format,
            header,
            rows,
            origin,
        ))
    }

    fn lower_table_width(
        width: hir::TableWidth,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<WordTableWidth> {
        match width {
            hir::TableWidth::Auto => Some(WordTableWidth::Auto),
            hir::TableWidth::Absolute(length) => {
                Some(WordTableWidth::Twips(Self::lower_twips(length)))
            }
            hir::TableWidth::Percent {
                numerator,
                denominator,
            } => {
                let value = Self::round_scaled(numerator, denominator, 50, 1)
                    .and_then(|value| u32::try_from(value).ok())
                    .filter(|value| (1..=5_000).contains(value));
                match value {
                    Some(value) => Some(WordTableWidth::Percent(PercentFiftieths::from_validated(
                        value,
                    ))),
                    None => {
                        diagnostics.push(Diagnostic::invalid_table_width_combination(
                            "a percentage is not representable in fiftieths of one percent",
                            origin,
                        ));
                        None
                    }
                }
            }
        }
    }

    fn lower_table_cell_margins(margins: hir::TableCellMargins) -> WordTableCellMargins {
        let (top, right, bottom, left) = margins.into_parts();
        WordTableCellMargins::new(
            top.map(Self::lower_twips),
            right.map(Self::lower_twips),
            bottom.map(Self::lower_twips),
            left.map(Self::lower_twips),
        )
    }

    fn lower_table_borders(borders: hir::TableBorders) -> WordTableBorders {
        let (top, left, bottom, right, inside_horizontal, inside_vertical) = borders.into_parts();
        WordTableBorders::new(
            top.map(Self::lower_paragraph_border),
            left.map(Self::lower_paragraph_border),
            bottom.map(Self::lower_paragraph_border),
            right.map(Self::lower_paragraph_border),
            inside_horizontal.map(Self::lower_paragraph_border),
            inside_vertical.map(Self::lower_paragraph_border),
        )
    }

    fn lower_table_cell_borders(borders: hir::TableCellBorders) -> WordTableCellBorders {
        let (
            top,
            left,
            bottom,
            right,
            inside_horizontal,
            inside_vertical,
            diagonal_down,
            diagonal_up,
        ) = borders.into_parts();
        WordTableCellBorders::new(
            top.map(Self::lower_paragraph_border),
            left.map(Self::lower_paragraph_border),
            bottom.map(Self::lower_paragraph_border),
            right.map(Self::lower_paragraph_border),
            inside_horizontal.map(Self::lower_paragraph_border),
            inside_vertical.map(Self::lower_paragraph_border),
            diagonal_down.map(Self::lower_paragraph_border),
            diagonal_up.map(Self::lower_paragraph_border),
        )
    }

    fn lower_table_format(format: hir::TableFormat) -> WordTableFormat {
        let (alignment, indent, direction, cell_spacing, cell_margins, borders, shading) =
            format.into_parts();
        WordTableFormat::new(
            alignment.map(|value| match value {
                hir::TableAlignment::Start => WordTableAlignment::Start,
                hir::TableAlignment::Center => WordTableAlignment::Center,
                hir::TableAlignment::End => WordTableAlignment::End,
            }),
            indent.map(Self::lower_twips),
            direction.map(|value| match value {
                hir::TableDirection::Ltr => WordTableDirection::Ltr,
                hir::TableDirection::Rtl => WordTableDirection::Rtl,
            }),
            cell_spacing.map(Self::lower_twips),
            cell_margins.map(Self::lower_table_cell_margins),
            Self::lower_table_borders(borders),
            shading.map(Self::lower_paragraph_shading),
        )
    }

    fn lower_table_row_format(format: hir::TableRowFormat) -> WordTableRowFormat {
        let (height, allow_split) = format.into_parts();
        WordTableRowFormat::new(
            height.map(|height| match height {
                hir::TableRowHeight::AtLeast(value) => {
                    WordTableRowHeight::AtLeast(Self::lower_twips(value))
                }
                hir::TableRowHeight::Exact(value) => {
                    WordTableRowHeight::Exact(Self::lower_twips(value))
                }
            }),
            allow_split,
        )
    }

    fn lower_table_cell_format(format: hir::TableCellFormat) -> WordTableCellFormat {
        let (margins, borders, shading, vertical_alignment, text_direction, wrap, fit_text) =
            format.into_parts();
        WordTableCellFormat::new(
            margins.map(Self::lower_table_cell_margins),
            Self::lower_table_cell_borders(borders),
            shading.map(Self::lower_paragraph_shading),
            vertical_alignment.map(|value| match value {
                hir::TableCellVerticalAlignment::Top => WordTableCellVerticalAlignment::Top,
                hir::TableCellVerticalAlignment::Center => WordTableCellVerticalAlignment::Center,
                hir::TableCellVerticalAlignment::Bottom => WordTableCellVerticalAlignment::Bottom,
            }),
            text_direction.map(|value| match value {
                hir::ParagraphTextDirection::Horizontal => WordTextDirection::Horizontal,
                hir::ParagraphTextDirection::Vertical => WordTextDirection::Vertical,
                hir::ParagraphTextDirection::BottomToTop => WordTextDirection::BottomToTop,
                hir::ParagraphTextDirection::HorizontalRotated => {
                    WordTextDirection::HorizontalRotated
                }
                hir::ParagraphTextDirection::VerticalRotated => WordTextDirection::VerticalRotated,
                hir::ParagraphTextDirection::VerticalLeftToRightRotated => {
                    WordTextDirection::VerticalLeftToRightRotated
                }
            }),
            wrap,
            fit_text,
        )
    }

    fn combine_widths(widths: &[WordTableWidth]) -> Result<Option<WordTableWidth>, ()> {
        let Some(first) = widths.first() else {
            return Ok(None);
        };
        match first {
            WordTableWidth::Auto => Ok(widths
                .iter()
                .all(|width| matches!(width, WordTableWidth::Auto))
                .then_some(WordTableWidth::Auto)),
            WordTableWidth::Twips(_) => {
                let mut total = 0_u32;
                for width in widths {
                    let WordTableWidth::Twips(width) = width else {
                        return Ok(None);
                    };
                    total = total.checked_add(width.value()).ok_or(())?;
                }
                Ok(Some(WordTableWidth::Twips(Twips::from_rounded(total))))
            }
            WordTableWidth::Percent(_) => {
                let mut total = 0_u32;
                for width in widths {
                    let WordTableWidth::Percent(width) = width else {
                        return Ok(None);
                    };
                    total = total.checked_add(width.value()).ok_or(())?;
                }
                Ok(Some(WordTableWidth::Percent(
                    PercentFiftieths::from_validated(total),
                )))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_table_grid_rows(
        columns: &[WordTableWidth],
        column_count: usize,
        occupancy: &[CellOccupancy],
        row_origins: &[SourceSpan],
        row_controls: Vec<Option<hir::ContentControlProperties>>,
        row_formats: Vec<WordTableRowFormat>,
        pending: &mut [PendingCell],
        resource_by_asset: &[Option<ImageResourceId>],
        includes_headings: &mut bool,
        numbering: &mut NumberingCatalog,
        flows: &mut [Option<hir::Flow>],
        stories: &mut StoryArena,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Vec<TableRow>> {
        let mut rows = Vec::with_capacity(row_origins.len());
        for (row_index, ((row_origin, row_format), row_control)) in row_origins
            .iter()
            .zip(row_formats)
            .zip(row_controls)
            .enumerate()
        {
            let mut cells = Vec::new();
            let mut column = 0;
            while column < column_count {
                let occupancy = occupancy[row_index * column_count + column];
                let (id, vertical_merge, source_blocks, control) = match occupancy {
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
                            cell.control.take(),
                        )
                    }
                    CellOccupancy::VerticalContinuation(id) => {
                        (id, WordVerticalMerge::Continue, Vec::new(), None)
                    }
                    CellOccupancy::HorizontalContinuation(_)
                    | CellOccupancy::BothContinuation(_) => {
                        unreachable!("table row iteration skips horizontal continuations")
                    }
                };
                let cell = &pending[id.index()];
                debug_assert_eq!(cell.grid_start, column);
                let grid_span = cell.column_span;
                let width = match Self::combine_widths(&columns[column..column + grid_span.get()]) {
                    Ok(width) => width,
                    Err(()) => {
                        diagnostics.push(Diagnostic::invalid_table_width_combination(
                            "combined merged-cell widths overflow the Word table width",
                            cell.origin,
                        ));
                        return None;
                    }
                };
                let mut blocks = Self::lower_flow(
                    source_blocks,
                    resource_by_asset,
                    includes_headings,
                    numbering,
                    flows,
                    stories,
                    diagnostics,
                );
                if !matches!(blocks.last(), Some(Block::Paragraph(_))) {
                    blocks.push(Block::Paragraph(Self::lower_paragraph(
                        hir::InlineSequence::new(Vec::new()),
                        ParagraphProperties::default(),
                        cell.origin,
                        ParagraphSyntaxOrigin::TableCell,
                    )));
                }
                cells.push(TableCell::new(
                    width,
                    grid_span,
                    vertical_merge,
                    Self::lower_table_cell_format(cell.format),
                    control.map(Self::lower_content_control_properties),
                    blocks,
                    cell.origin,
                ));
                column += grid_span.get();
            }
            rows.push(TableRow::new(
                cells,
                row_format,
                row_control.map(Self::lower_content_control_properties),
                *row_origin,
            ));
        }
        Some(rows)
    }
}
