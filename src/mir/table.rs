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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTableLayout {
    Fixed,
    Autofit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PercentFiftieths(u32);

impl PercentFiftieths {
    pub(crate) const fn from_validated(value: u32) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTableWidth {
    Auto,
    Twips(Twips),
    Percent(PercentFiftieths),
}

pub(crate) struct TableGrid {
    columns: Vec<WordTableWidth>,
    row_count: usize,
    occupancy: Vec<CellOccupancy>,
}

impl TableGrid {
    pub(crate) const fn new(
        columns: Vec<WordTableWidth>,
        row_count: usize,
        occupancy: Vec<CellOccupancy>,
    ) -> Self {
        Self {
            columns,
            row_count,
            occupancy,
        }
    }

    pub(crate) fn into_parts(self) -> (Vec<WordTableWidth>, usize, Vec<CellOccupancy>) {
        (self.columns, self.row_count, self.occupancy)
    }
}

pub(crate) struct Table {
    layout: WordTableLayout,
    width: WordTableWidth,
    grid: TableGrid,
    header: Option<TableRow>,
    rows: Vec<TableRow>,
    origin: SourceSpan,
}

impl Table {
    pub(crate) const fn new(
        layout: WordTableLayout,
        width: WordTableWidth,
        grid: TableGrid,
        header: Option<TableRow>,
        rows: Vec<TableRow>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            layout,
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
        WordTableLayout,
        WordTableWidth,
        TableGrid,
        Option<TableRow>,
        Vec<TableRow>,
        SourceSpan,
    ) {
        (
            self.layout,
            self.width,
            self.grid,
            self.header,
            self.rows,
            self.origin,
        )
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
    width: Option<WordTableWidth>,
    grid_span: NonZeroUsize,
    vertical_merge: WordVerticalMerge,
    paragraph: Paragraph,
    origin: SourceSpan,
}

impl TableCell {
    pub(crate) const fn new(
        width: Option<WordTableWidth>,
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
        Option<WordTableWidth>,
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
