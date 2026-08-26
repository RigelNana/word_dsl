use std::num::NonZeroUsize;

use super::*;
/// A non-negative table measurement in twentieths of a point.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Twips(u32);

impl Twips {
    pub(crate) const fn from_validated(value: u32) -> Self {
        Self(value)
    }

    /// Returns the measurement in twentieths of a point.
    pub const fn value(self) -> u32 {
        self.0
    }
}

/// A complete fixed-layout table grid.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableGrid {
    columns: Vec<Twips>,
}

impl TableGrid {
    pub(crate) const fn from_validated(columns: Vec<Twips>) -> Self {
        Self { columns }
    }

    /// Returns all grid-column widths in order.
    pub fn columns(&self) -> &[Twips] {
        &self.columns
    }
}

/// A fixed-layout Word table.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Table {
    width: Twips,
    grid: TableGrid,
    header: Option<TableRow>,
    rows: Vec<TableRow>,
    origin: SourceSpan,
}

impl Table {
    pub(crate) const fn from_source(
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

    pub(crate) const fn width(&self) -> Twips {
        self.width
    }

    pub(crate) const fn grid(&self) -> &TableGrid {
        &self.grid
    }

    pub(crate) const fn header(&self) -> Option<&TableRow> {
        self.header.as_ref()
    }

    pub(crate) fn rows(&self) -> &[TableRow] {
        &self.rows
    }

    /// Returns the originating DSL range.
    pub const fn origin(&self) -> SourceSpan {
        self.origin
    }
}

/// One fixed-table row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableRow {
    cells: Vec<TableCell>,
    origin: SourceSpan,
}

impl TableRow {
    pub(crate) const fn from_source(cells: Vec<TableCell>, origin: SourceSpan) -> Self {
        Self { cells, origin }
    }

    pub(crate) fn cells(&self) -> &[TableCell] {
        &self.cells
    }
}

/// One fixed-table cell containing its required final paragraph.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableCell {
    width: Twips,
    grid_span: NonZeroUsize,
    vertical_merge: WordVerticalMerge,
    paragraph: Paragraph,
    origin: SourceSpan,
}

impl TableCell {
    pub(crate) const fn from_source(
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

    pub(crate) const fn width(&self) -> Twips {
        self.width
    }

    pub(crate) const fn grid_span(&self) -> NonZeroUsize {
        self.grid_span
    }

    pub(crate) const fn vertical_merge(&self) -> WordVerticalMerge {
        self.vertical_merge
    }

    pub(crate) const fn paragraph(&self) -> &Paragraph {
        &self.paragraph
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum WordVerticalMerge {
    #[default]
    None,
    Restart,
    Continue,
}
