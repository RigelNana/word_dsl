use std::num::NonZeroUsize;

use crate::source::SourceSpan;

use super::{InlineSequence, Length};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TableLayout {
    Fixed,
    Autofit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TableWidth {
    Auto,
    Absolute(Length),
    Percent { numerator: u128, denominator: u128 },
}

pub(crate) struct Table {
    layout: Option<TableLayout>,
    width: Option<TableWidth>,
    columns: Vec<TableWidth>,
    header: Option<TableRow>,
    rows: Vec<TableRow>,
    origin: SourceSpan,
}

pub(crate) type TableParts = (
    Option<TableLayout>,
    Option<TableWidth>,
    Vec<TableWidth>,
    Option<TableRow>,
    Vec<TableRow>,
    SourceSpan,
);

impl Table {
    pub(crate) const fn new(
        layout: Option<TableLayout>,
        width: Option<TableWidth>,
        columns: Vec<TableWidth>,
        header: Option<TableRow>,
        rows: Vec<TableRow>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            layout,
            width,
            columns,
            header,
            rows,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> TableParts {
        (
            self.layout,
            self.width,
            self.columns,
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

pub(crate) struct TableCell {
    content: InlineSequence,
    row_span: NonZeroUsize,
    column_span: NonZeroUsize,
    origin: SourceSpan,
}

impl TableCell {
    pub(crate) const fn new(
        content: InlineSequence,
        row_span: NonZeroUsize,
        column_span: NonZeroUsize,
        origin: SourceSpan,
    ) -> Self {
        Self {
            content,
            row_span,
            column_span,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (InlineSequence, NonZeroUsize, NonZeroUsize, SourceSpan) {
        (self.content, self.row_span, self.column_span, self.origin)
    }
}
