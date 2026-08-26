use std::num::NonZeroUsize;

use crate::source::SourceSpan;

use super::{Paragraph, Twips};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TableCellId(u32);

impl TableCellId {
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CellOccupancy {
    Start(TableCellId),
    HorizontalContinuation(TableCellId),
    VerticalContinuation(TableCellId),
    BothContinuation(TableCellId),
}

pub(crate) struct TableGrid {
    columns: Vec<Twips>,
    row_count: usize,
    occupancy: Vec<CellOccupancy>,
}

impl TableGrid {
    pub(crate) const fn new(
        columns: Vec<Twips>,
        row_count: usize,
        occupancy: Vec<CellOccupancy>,
    ) -> Self {
        Self {
            columns,
            row_count,
            occupancy,
        }
    }

    pub(crate) fn into_parts(self) -> (Vec<Twips>, usize, Vec<CellOccupancy>) {
        (self.columns, self.row_count, self.occupancy)
    }
}

pub(crate) struct Table {
    width: Twips,
    grid: TableGrid,
    header: Option<TableRow>,
    rows: Vec<TableRow>,
    origin: SourceSpan,
}

impl Table {
    pub(crate) const fn new(
        width: Twips,
        grid: TableGrid,
        header: Option<TableRow>,
        rows: Vec<TableRow>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            width,
            grid,
            header,
            rows,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Twips,
        TableGrid,
        Option<TableRow>,
        Vec<TableRow>,
        SourceSpan,
    ) {
        (self.width, self.grid, self.header, self.rows, self.origin)
    }
}

pub(crate) struct TableRow {
    cells: Vec<TableCell>,
    origin: SourceSpan,
}

impl TableRow {
    pub(crate) const fn new(cells: Vec<TableCell>, origin: SourceSpan) -> Self {
        Self { cells, origin }
    }

    pub(crate) fn into_parts(self) -> (Vec<TableCell>, SourceSpan) {
        (self.cells, self.origin)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum WordVerticalMerge {
    #[default]
    None,
    Restart,
    Continue,
}

pub(crate) struct TableCell {
    width: Twips,
    grid_span: NonZeroUsize,
    vertical_merge: WordVerticalMerge,
    paragraph: Paragraph,
    origin: SourceSpan,
}

impl TableCell {
    pub(crate) const fn new(
        width: Twips,
        grid_span: NonZeroUsize,
        vertical_merge: WordVerticalMerge,
        paragraph: Paragraph,
        origin: SourceSpan,
    ) -> Self {
        Self {
            width,
            grid_span,
            vertical_merge,
            paragraph,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Twips,
        NonZeroUsize,
        WordVerticalMerge,
        Paragraph,
        SourceSpan,
    ) {
        (
            self.width,
            self.grid_span,
            self.vertical_merge,
            self.paragraph,
            self.origin,
        )
    }
}
