use std::num::NonZeroUsize;

use crate::source::SourceSpan;

use super::{
    Block, ContentControlProperties, Length, ParagraphBorder, ParagraphShading, ParagraphStyleId,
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

    pub(crate) const fn merge_over(self, fallback: Self) -> Self {
        Self {
            top: match self.top {
                Some(v) => Some(v),
                None => fallback.top,
            },
            right: match self.right {
                Some(v) => Some(v),
                None => fallback.right,
            },
            bottom: match self.bottom {
                Some(v) => Some(v),
                None => fallback.bottom,
            },
            left: match self.left {
                Some(v) => Some(v),
                None => fallback.left,
            },
        }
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

    pub(crate) const fn merge_over(self, fallback: Self) -> Self {
        Self {
            top: match self.top {
                Some(v) => Some(v),
                None => fallback.top,
            },
            left: match self.left {
                Some(v) => Some(v),
                None => fallback.left,
            },
            bottom: match self.bottom {
                Some(v) => Some(v),
                None => fallback.bottom,
            },
            right: match self.right {
                Some(v) => Some(v),
                None => fallback.right,
            },
            inside_horizontal: match self.inside_horizontal {
                Some(v) => Some(v),
                None => fallback.inside_horizontal,
            },
            inside_vertical: match self.inside_vertical {
                Some(v) => Some(v),
                None => fallback.inside_vertical,
            },
        }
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

    pub(crate) const fn merge_over(self, fallback: Self) -> Self {
        Self {
            top: match self.top {
                Some(v) => Some(v),
                None => fallback.top,
            },
            left: match self.left {
                Some(v) => Some(v),
                None => fallback.left,
            },
            bottom: match self.bottom {
                Some(v) => Some(v),
                None => fallback.bottom,
            },
            right: match self.right {
                Some(v) => Some(v),
                None => fallback.right,
            },
            inside_horizontal: match self.inside_horizontal {
                Some(v) => Some(v),
                None => fallback.inside_horizontal,
            },
            inside_vertical: match self.inside_vertical {
                Some(v) => Some(v),
                None => fallback.inside_vertical,
            },
            diagonal_down: match self.diagonal_down {
                Some(v) => Some(v),
                None => fallback.diagonal_down,
            },
            diagonal_up: match self.diagonal_up {
                Some(v) => Some(v),
                None => fallback.diagonal_up,
            },
        }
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

    pub(crate) fn header_mut(&mut self) -> Option<&mut TableRow> {
        self.header.as_mut()
    }

    pub(crate) fn rows_mut(&mut self) -> &mut [TableRow] {
        &mut self.rows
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

    pub(crate) fn cells_mut(&mut self) -> &mut [TableCell] {
        &mut self.cells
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

    pub(crate) fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.content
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

/// Row- and cell-level defaults for either the header (`header:`) or body rows (`row:`)
/// of a reusable `style <name>: table { ... }` declaration.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TableSectionStyle {
    height: Option<TableRowHeight>,
    allow_split: Option<bool>,
    margins: Option<TableCellMargins>,
    borders: TableCellBorders,
    shading: Option<ParagraphShading>,
    vertical_alignment: Option<TableCellVerticalAlignment>,
    text_direction: Option<ParagraphTextDirection>,
    wrap: Option<bool>,
    fit_text: Option<bool>,
    paragraph_style: Option<ParagraphStyleId>,
}

impl TableSectionStyle {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        height: Option<TableRowHeight>,
        allow_split: Option<bool>,
        margins: Option<TableCellMargins>,
        borders: TableCellBorders,
        shading: Option<ParagraphShading>,
        vertical_alignment: Option<TableCellVerticalAlignment>,
        text_direction: Option<ParagraphTextDirection>,
        wrap: Option<bool>,
        fit_text: Option<bool>,
        paragraph_style: Option<ParagraphStyleId>,
    ) -> Self {
        Self {
            height,
            allow_split,
            margins,
            borders,
            shading,
            vertical_alignment,
            text_direction,
            wrap,
            fit_text,
            paragraph_style,
        }
    }

    pub(crate) const fn height(&self) -> Option<TableRowHeight> {
        self.height
    }

    pub(crate) const fn allow_split(&self) -> Option<bool> {
        self.allow_split
    }

    pub(crate) const fn margins(&self) -> Option<TableCellMargins> {
        self.margins
    }

    pub(crate) const fn borders(&self) -> TableCellBorders {
        self.borders
    }

    pub(crate) const fn shading(&self) -> Option<ParagraphShading> {
        self.shading
    }

    pub(crate) const fn vertical_alignment(&self) -> Option<TableCellVerticalAlignment> {
        self.vertical_alignment
    }

    pub(crate) const fn text_direction(&self) -> Option<ParagraphTextDirection> {
        self.text_direction
    }

    pub(crate) const fn wrap(&self) -> Option<bool> {
        self.wrap
    }

    pub(crate) const fn fit_text(&self) -> Option<bool> {
        self.fit_text
    }

    pub(crate) const fn paragraph_style(&self) -> Option<ParagraphStyleId> {
        self.paragraph_style
    }
}

/// Alternating row shading configuration for body rows of a reusable table style.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TableZebraStyle {
    odd: Option<ParagraphShading>,
    even: Option<ParagraphShading>,
}

impl TableZebraStyle {
    pub(crate) const fn new(odd: Option<ParagraphShading>, even: Option<ParagraphShading>) -> Self {
        Self { odd, even }
    }

    pub(crate) const fn even_only(shading: ParagraphShading) -> Self {
        Self {
            odd: None,
            even: Some(shading),
        }
    }

    /// Returns the zebra shading for a 0-based body row index (`0` = 1st/odd row, `1` = 2nd/even row).
    pub(crate) const fn shading_for_row(&self, row_index: usize) -> Option<ParagraphShading> {
        if row_index.is_multiple_of(2) {
            self.odd
        } else {
            self.even
        }
    }
}

/// Reusable table formatting definition lowered from `style <name>: table { ... }`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TableStyleDefinition {
    layout: Option<TableLayout>,
    width: Option<TableWidth>,
    alignment: Option<TableAlignment>,
    indent: Option<Length>,
    direction: Option<TableDirection>,
    cell_spacing: Option<Length>,
    cell_margins: Option<TableCellMargins>,
    borders: TableBorders,
    shading: Option<ParagraphShading>,
    header: TableSectionStyle,
    row: TableSectionStyle,
    zebra: Option<TableZebraStyle>,
}

impl TableStyleDefinition {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        layout: Option<TableLayout>,
        width: Option<TableWidth>,
        alignment: Option<TableAlignment>,
        indent: Option<Length>,
        direction: Option<TableDirection>,
        cell_spacing: Option<Length>,
        cell_margins: Option<TableCellMargins>,
        borders: TableBorders,
        shading: Option<ParagraphShading>,
        header: TableSectionStyle,
        row: TableSectionStyle,
        zebra: Option<TableZebraStyle>,
    ) -> Self {
        Self {
            layout,
            width,
            alignment,
            indent,
            direction,
            cell_spacing,
            cell_margins,
            borders,
            shading,
            header,
            row,
            zebra,
        }
    }

    pub(crate) const fn layout(&self) -> Option<TableLayout> {
        self.layout
    }

    pub(crate) const fn width(&self) -> Option<TableWidth> {
        self.width
    }

    pub(crate) const fn alignment(&self) -> Option<TableAlignment> {
        self.alignment
    }

    pub(crate) const fn indent(&self) -> Option<Length> {
        self.indent
    }

    pub(crate) const fn direction(&self) -> Option<TableDirection> {
        self.direction
    }

    pub(crate) const fn cell_spacing(&self) -> Option<Length> {
        self.cell_spacing
    }

    pub(crate) const fn cell_margins(&self) -> Option<TableCellMargins> {
        self.cell_margins
    }

    pub(crate) const fn borders(&self) -> TableBorders {
        self.borders
    }

    pub(crate) const fn shading(&self) -> Option<ParagraphShading> {
        self.shading
    }

    pub(crate) const fn header(&self) -> &TableSectionStyle {
        &self.header
    }

    pub(crate) const fn row(&self) -> &TableSectionStyle {
        &self.row
    }

    pub(crate) const fn zebra(&self) -> Option<&TableZebraStyle> {
        self.zebra.as_ref()
    }
}
