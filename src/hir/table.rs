use std::num::NonZeroUsize;

use crate::source::SourceSpan;

use super::{
    Block, ContentControlProperties, Length, ParagraphBorder, ParagraphShading,
    ParagraphTextDirection,
};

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TableAlignment {
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TableDirection {
    Ltr,
    Rtl,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TableCellMargins {
    top: Option<Length>,
    right: Option<Length>,
    bottom: Option<Length>,
    left: Option<Length>,
}

impl TableCellMargins {
    pub(crate) const fn new(
        top: Option<Length>,
        right: Option<Length>,
        bottom: Option<Length>,
        left: Option<Length>,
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
    ) -> (
        Option<Length>,
        Option<Length>,
        Option<Length>,
        Option<Length>,
    ) {
        (self.top, self.right, self.bottom, self.left)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TableBorders {
    top: Option<ParagraphBorder>,
    left: Option<ParagraphBorder>,
    bottom: Option<ParagraphBorder>,
    right: Option<ParagraphBorder>,
    inside_horizontal: Option<ParagraphBorder>,
    inside_vertical: Option<ParagraphBorder>,
}

pub(crate) type TableBorderParts = (
    Option<ParagraphBorder>,
    Option<ParagraphBorder>,
    Option<ParagraphBorder>,
    Option<ParagraphBorder>,
    Option<ParagraphBorder>,
    Option<ParagraphBorder>,
);

impl TableBorders {
    pub(crate) const fn new(
        top: Option<ParagraphBorder>,
        left: Option<ParagraphBorder>,
        bottom: Option<ParagraphBorder>,
        right: Option<ParagraphBorder>,
        inside_horizontal: Option<ParagraphBorder>,
        inside_vertical: Option<ParagraphBorder>,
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

    pub(crate) const fn into_parts(self) -> TableBorderParts {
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
pub(crate) struct TableCellBorders {
    top: Option<ParagraphBorder>,
    left: Option<ParagraphBorder>,
    bottom: Option<ParagraphBorder>,
    right: Option<ParagraphBorder>,
    inside_horizontal: Option<ParagraphBorder>,
    inside_vertical: Option<ParagraphBorder>,
    diagonal_down: Option<ParagraphBorder>,
    diagonal_up: Option<ParagraphBorder>,
}

pub(crate) type TableCellBorderParts = (
    Option<ParagraphBorder>,
    Option<ParagraphBorder>,
    Option<ParagraphBorder>,
    Option<ParagraphBorder>,
    Option<ParagraphBorder>,
    Option<ParagraphBorder>,
    Option<ParagraphBorder>,
    Option<ParagraphBorder>,
);

impl TableCellBorders {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        top: Option<ParagraphBorder>,
        left: Option<ParagraphBorder>,
        bottom: Option<ParagraphBorder>,
        right: Option<ParagraphBorder>,
        inside_horizontal: Option<ParagraphBorder>,
        inside_vertical: Option<ParagraphBorder>,
        diagonal_down: Option<ParagraphBorder>,
        diagonal_up: Option<ParagraphBorder>,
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

    pub(crate) const fn into_parts(self) -> TableCellBorderParts {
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
pub(crate) struct TableFormat {
    alignment: Option<TableAlignment>,
    indent: Option<Length>,
    direction: Option<TableDirection>,
    cell_spacing: Option<Length>,
    cell_margins: Option<TableCellMargins>,
    borders: TableBorders,
    shading: Option<ParagraphShading>,
}

pub(crate) type TableFormatParts = (
    Option<TableAlignment>,
    Option<Length>,
    Option<TableDirection>,
    Option<Length>,
    Option<TableCellMargins>,
    TableBorders,
    Option<ParagraphShading>,
);

impl TableFormat {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        alignment: Option<TableAlignment>,
        indent: Option<Length>,
        direction: Option<TableDirection>,
        cell_spacing: Option<Length>,
        cell_margins: Option<TableCellMargins>,
        borders: TableBorders,
        shading: Option<ParagraphShading>,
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

    pub(crate) const fn into_parts(self) -> TableFormatParts {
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
pub(crate) enum TableRowHeight {
    AtLeast(Length),
    Exact(Length),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TableRowFormat {
    height: Option<TableRowHeight>,
    allow_split: Option<bool>,
}

impl TableRowFormat {
    pub(crate) const fn new(height: Option<TableRowHeight>, allow_split: Option<bool>) -> Self {
        Self {
            height,
            allow_split,
        }
    }

    pub(crate) const fn into_parts(self) -> (Option<TableRowHeight>, Option<bool>) {
        (self.height, self.allow_split)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TableCellVerticalAlignment {
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TableCellFormat {
    margins: Option<TableCellMargins>,
    borders: TableCellBorders,
    shading: Option<ParagraphShading>,
    vertical_alignment: Option<TableCellVerticalAlignment>,
    text_direction: Option<ParagraphTextDirection>,
    wrap: Option<bool>,
    fit_text: Option<bool>,
}

pub(crate) type TableCellFormatParts = (
    Option<TableCellMargins>,
    TableCellBorders,
    Option<ParagraphShading>,
    Option<TableCellVerticalAlignment>,
    Option<ParagraphTextDirection>,
    Option<bool>,
    Option<bool>,
);

impl TableCellFormat {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        margins: Option<TableCellMargins>,
        borders: TableCellBorders,
        shading: Option<ParagraphShading>,
        vertical_alignment: Option<TableCellVerticalAlignment>,
        text_direction: Option<ParagraphTextDirection>,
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

    pub(crate) const fn into_parts(self) -> TableCellFormatParts {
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

pub(crate) struct Table {
    layout: Option<TableLayout>,
    width: Option<TableWidth>,
    columns: Vec<TableWidth>,
    format: TableFormat,
    header: Option<TableRow>,
    rows: Vec<TableRow>,
    origin: SourceSpan,
}

pub(crate) type TableParts = (
    Option<TableLayout>,
    Option<TableWidth>,
    Vec<TableWidth>,
    TableFormat,
    Option<TableRow>,
    Vec<TableRow>,
    SourceSpan,
);

impl Table {
    pub(crate) const fn new(
        layout: Option<TableLayout>,
        width: Option<TableWidth>,
        columns: Vec<TableWidth>,
        format: TableFormat,
        header: Option<TableRow>,
        rows: Vec<TableRow>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            layout,
            width,
            columns,
            format,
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
            self.format,
            self.header,
            self.rows,
            self.origin,
        )
    }
}

pub(crate) struct TableRow {
    cells: Vec<TableCell>,
    format: TableRowFormat,
    control: Option<ContentControlProperties>,
    origin: SourceSpan,
}

impl TableRow {
    pub(crate) const fn new(
        cells: Vec<TableCell>,
        format: TableRowFormat,
        control: Option<ContentControlProperties>,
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
        TableRowFormat,
        Option<ContentControlProperties>,
        SourceSpan,
    ) {
        (self.cells, self.format, self.control, self.origin)
    }
}

pub(crate) struct TableCell {
    content: Vec<Block>,
    row_span: NonZeroUsize,
    column_span: NonZeroUsize,
    format: TableCellFormat,
    control: Option<ContentControlProperties>,
    origin: SourceSpan,
}

impl TableCell {
    pub(crate) const fn new(
        content: Vec<Block>,
        row_span: NonZeroUsize,
        column_span: NonZeroUsize,
        format: TableCellFormat,
        control: Option<ContentControlProperties>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            content,
            row_span,
            column_span,
            format,
            control,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<Block>,
        NonZeroUsize,
        NonZeroUsize,
        TableCellFormat,
        Option<ContentControlProperties>,
        SourceSpan,
    ) {
        (
            self.content,
            self.row_span,
            self.column_span,
            self.format,
            self.control,
            self.origin,
        )
    }
}
