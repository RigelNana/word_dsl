use std::num::NonZeroUsize;

use crate::source::SourceSpan;

use super::{
    Block, Twips, WordContentControlProperties, WordParagraphBorder, WordParagraphShading,
    WordTextDirection,
};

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTableAlignment {
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTableDirection {
    Ltr,
    Rtl,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordTableCellMargins {
    top: Option<Twips>,
    right: Option<Twips>,
    bottom: Option<Twips>,
    left: Option<Twips>,
}

impl WordTableCellMargins {
    pub(crate) const fn new(
        top: Option<Twips>,
        right: Option<Twips>,
        bottom: Option<Twips>,
        left: Option<Twips>,
    ) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub(crate) const fn into_parts(
        self,
    ) -> (Option<Twips>, Option<Twips>, Option<Twips>, Option<Twips>) {
        (self.top, self.right, self.bottom, self.left)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordTableBorders {
    top: Option<WordParagraphBorder>,
    left: Option<WordParagraphBorder>,
    bottom: Option<WordParagraphBorder>,
    right: Option<WordParagraphBorder>,
    inside_horizontal: Option<WordParagraphBorder>,
    inside_vertical: Option<WordParagraphBorder>,
}

pub(crate) type WordTableBorderParts = (
    Option<WordParagraphBorder>,
    Option<WordParagraphBorder>,
    Option<WordParagraphBorder>,
    Option<WordParagraphBorder>,
    Option<WordParagraphBorder>,
    Option<WordParagraphBorder>,
);

impl WordTableBorders {
    pub(crate) const fn new(
        top: Option<WordParagraphBorder>,
        left: Option<WordParagraphBorder>,
        bottom: Option<WordParagraphBorder>,
        right: Option<WordParagraphBorder>,
        inside_horizontal: Option<WordParagraphBorder>,
        inside_vertical: Option<WordParagraphBorder>,
    ) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
            inside_horizontal,
            inside_vertical,
        }
    }

    pub(crate) const fn into_parts(self) -> WordTableBorderParts {
        (
            self.top,
            self.left,
            self.bottom,
            self.right,
            self.inside_horizontal,
            self.inside_vertical,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordTableCellBorders {
    top: Option<WordParagraphBorder>,
    left: Option<WordParagraphBorder>,
    bottom: Option<WordParagraphBorder>,
    right: Option<WordParagraphBorder>,
    inside_horizontal: Option<WordParagraphBorder>,
    inside_vertical: Option<WordParagraphBorder>,
    diagonal_down: Option<WordParagraphBorder>,
    diagonal_up: Option<WordParagraphBorder>,
}

pub(crate) type WordTableCellBorderParts = (
    Option<WordParagraphBorder>,
    Option<WordParagraphBorder>,
    Option<WordParagraphBorder>,
    Option<WordParagraphBorder>,
    Option<WordParagraphBorder>,
    Option<WordParagraphBorder>,
    Option<WordParagraphBorder>,
    Option<WordParagraphBorder>,
);

impl WordTableCellBorders {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        top: Option<WordParagraphBorder>,
        left: Option<WordParagraphBorder>,
        bottom: Option<WordParagraphBorder>,
        right: Option<WordParagraphBorder>,
        inside_horizontal: Option<WordParagraphBorder>,
        inside_vertical: Option<WordParagraphBorder>,
        diagonal_down: Option<WordParagraphBorder>,
        diagonal_up: Option<WordParagraphBorder>,
    ) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
            inside_horizontal,
            inside_vertical,
            diagonal_down,
            diagonal_up,
        }
    }

    pub(crate) const fn into_parts(self) -> WordTableCellBorderParts {
        (
            self.top,
            self.left,
            self.bottom,
            self.right,
            self.inside_horizontal,
            self.inside_vertical,
            self.diagonal_down,
            self.diagonal_up,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordTableFormat {
    alignment: Option<WordTableAlignment>,
    indent: Option<Twips>,
    direction: Option<WordTableDirection>,
    cell_spacing: Option<Twips>,
    cell_margins: Option<WordTableCellMargins>,
    borders: WordTableBorders,
    shading: Option<WordParagraphShading>,
}

pub(crate) type WordTableFormatParts = (
    Option<WordTableAlignment>,
    Option<Twips>,
    Option<WordTableDirection>,
    Option<Twips>,
    Option<WordTableCellMargins>,
    WordTableBorders,
    Option<WordParagraphShading>,
);

impl WordTableFormat {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        alignment: Option<WordTableAlignment>,
        indent: Option<Twips>,
        direction: Option<WordTableDirection>,
        cell_spacing: Option<Twips>,
        cell_margins: Option<WordTableCellMargins>,
        borders: WordTableBorders,
        shading: Option<WordParagraphShading>,
    ) -> Self {
        Self {
            alignment,
            indent,
            direction,
            cell_spacing,
            cell_margins,
            borders,
            shading,
        }
    }

    pub(crate) const fn into_parts(self) -> WordTableFormatParts {
        (
            self.alignment,
            self.indent,
            self.direction,
            self.cell_spacing,
            self.cell_margins,
            self.borders,
            self.shading,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTableRowHeight {
    AtLeast(Twips),
    Exact(Twips),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordTableRowFormat {
    height: Option<WordTableRowHeight>,
    allow_split: Option<bool>,
}

impl WordTableRowFormat {
    pub(crate) const fn new(height: Option<WordTableRowHeight>, allow_split: Option<bool>) -> Self {
        Self {
            height,
            allow_split,
        }
    }

    pub(crate) const fn into_parts(self) -> (Option<WordTableRowHeight>, Option<bool>) {
        (self.height, self.allow_split)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTableCellVerticalAlignment {
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordTableCellFormat {
    margins: Option<WordTableCellMargins>,
    borders: WordTableCellBorders,
    shading: Option<WordParagraphShading>,
    vertical_alignment: Option<WordTableCellVerticalAlignment>,
    text_direction: Option<WordTextDirection>,
    wrap: Option<bool>,
    fit_text: Option<bool>,
}

pub(crate) type WordTableCellFormatParts = (
    Option<WordTableCellMargins>,
    WordTableCellBorders,
    Option<WordParagraphShading>,
    Option<WordTableCellVerticalAlignment>,
    Option<WordTextDirection>,
    Option<bool>,
    Option<bool>,
);

impl WordTableCellFormat {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        margins: Option<WordTableCellMargins>,
        borders: WordTableCellBorders,
        shading: Option<WordParagraphShading>,
        vertical_alignment: Option<WordTableCellVerticalAlignment>,
        text_direction: Option<WordTextDirection>,
        wrap: Option<bool>,
        fit_text: Option<bool>,
    ) -> Self {
        Self {
            margins,
            borders,
            shading,
            vertical_alignment,
            text_direction,
            wrap,
            fit_text,
        }
    }

    pub(crate) const fn into_parts(self) -> WordTableCellFormatParts {
        (
            self.margins,
            self.borders,
            self.shading,
            self.vertical_alignment,
            self.text_direction,
            self.wrap,
            self.fit_text,
        )
    }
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
    format: WordTableFormat,
    header: Option<TableRow>,
    rows: Vec<TableRow>,
    origin: SourceSpan,
}

impl Table {
    pub(crate) const fn new(
        layout: WordTableLayout,
        width: WordTableWidth,
        grid: TableGrid,
        format: WordTableFormat,
        header: Option<TableRow>,
        rows: Vec<TableRow>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            layout,
            width,
            grid,
            format,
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
        WordTableFormat,
        Option<TableRow>,
        Vec<TableRow>,
        SourceSpan,
    ) {
        (
            self.layout,
            self.width,
            self.grid,
            self.format,
            self.header,
            self.rows,
            self.origin,
        )
    }
}

pub(crate) struct TableRow {
    cells: Vec<TableCell>,
    format: WordTableRowFormat,
    control: Option<WordContentControlProperties>,
    origin: SourceSpan,
}

impl TableRow {
    pub(crate) const fn new(
        cells: Vec<TableCell>,
        format: WordTableRowFormat,
        control: Option<WordContentControlProperties>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            cells,
            format,
            control,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<TableCell>,
        WordTableRowFormat,
        Option<WordContentControlProperties>,
        SourceSpan,
    ) {
        (self.cells, self.format, self.control, self.origin)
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
    format: WordTableCellFormat,
    control: Option<WordContentControlProperties>,
    blocks: Vec<Block>,
    origin: SourceSpan,
}

impl TableCell {
    pub(crate) const fn new(
        width: Option<WordTableWidth>,
        grid_span: NonZeroUsize,
        vertical_merge: WordVerticalMerge,
        format: WordTableCellFormat,
        control: Option<WordContentControlProperties>,
        blocks: Vec<Block>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            width,
            grid_span,
            vertical_merge,
            format,
            control,
            blocks,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Option<WordTableWidth>,
        NonZeroUsize,
        WordVerticalMerge,
        WordTableCellFormat,
        Option<WordContentControlProperties>,
        Vec<Block>,
        SourceSpan,
    ) {
        (
            self.width,
            self.grid_span,
            self.vertical_merge,
            self.format,
            self.control,
            self.blocks,
            self.origin,
        )
    }
}
