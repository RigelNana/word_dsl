use super::*;

impl<W: Write + Seek> Emitter<W> {
    fn write_table_width<T: Write>(
        xml: &mut Writer<T>,
        name: &'static str,
        width: WordTableWidth,
    ) -> Result<(), EmitError> {
        match width {
            WordTableWidth::Auto => Self::write_table_width_attributes(xml, name, "0", "auto"),
            WordTableWidth::Twips(width) => {
                let value = width.value().to_string();
                Self::write_table_width_attributes(xml, name, &value, "dxa")
            }
            WordTableWidth::Percent(width) => {
                let value = width.value().to_string();
                Self::write_table_width_attributes(xml, name, &value, "pct")
            }
        }
    }

    fn write_table_width_attributes<T: Write>(
        xml: &mut Writer<T>,
        name: &'static str,
        value: &str,
        kind: &'static str,
    ) -> Result<(), EmitError> {
        let mut element = BytesStart::new(name);
        element.push_attribute(("w:w", value));
        element.push_attribute(("w:type", kind));
        xml.write_event(Event::Empty(element))?;
        Ok(())
    }
    fn write_table_margins<T: Write>(
        xml: &mut Writer<T>,
        name: &'static str,
        margins: crate::lir::WordTableCellMargins,
    ) -> Result<(), EmitError> {
        let (top, right, bottom, left) = margins.into_parts();
        if top.is_none() && left.is_none() && bottom.is_none() && right.is_none() {
            return Ok(());
        }
        xml.write_event(Event::Start(BytesStart::new(name)))?;
        for (side, margin) in [
            ("w:top", top),
            ("w:left", left),
            ("w:bottom", bottom),
            ("w:right", right),
        ] {
            if let Some(margin) = margin {
                Self::write_table_width(xml, side, WordTableWidth::Twips(margin))?;
            }
        }
        xml.write_event(Event::End(BytesEnd::new(name)))?;
        Ok(())
    }

    fn write_table_borders<T: Write>(
        xml: &mut Writer<T>,
        name: &'static str,
        borders: crate::lir::WordTableBorders,
    ) -> Result<(), EmitError> {
        let (top, left, bottom, right, inside_horizontal, inside_vertical) = borders.into_parts();
        if top.is_none()
            && left.is_none()
            && bottom.is_none()
            && right.is_none()
            && inside_horizontal.is_none()
            && inside_vertical.is_none()
        {
            return Ok(());
        }
        xml.write_event(Event::Start(BytesStart::new(name)))?;
        for (side, border) in [
            ("w:top", top),
            ("w:left", left),
            ("w:bottom", bottom),
            ("w:right", right),
            ("w:insideH", inside_horizontal),
            ("w:insideV", inside_vertical),
        ] {
            if let Some(border) = border {
                Self::write_border_element(xml, side, border)?;
            }
        }
        xml.write_event(Event::End(BytesEnd::new(name)))?;
        Ok(())
    }

    fn write_table_cell_borders<T: Write>(
        xml: &mut Writer<T>,
        borders: crate::lir::WordTableCellBorders,
    ) -> Result<(), EmitError> {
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
        if top.is_none()
            && left.is_none()
            && bottom.is_none()
            && right.is_none()
            && inside_horizontal.is_none()
            && inside_vertical.is_none()
            && diagonal_down.is_none()
            && diagonal_up.is_none()
        {
            return Ok(());
        }
        xml.write_event(Event::Start(BytesStart::new("w:tcBorders")))?;
        for (side, border) in [
            ("w:top", top),
            ("w:left", left),
            ("w:bottom", bottom),
            ("w:right", right),
            ("w:insideH", inside_horizontal),
            ("w:insideV", inside_vertical),
            ("w:tl2br", diagonal_down),
            ("w:tr2bl", diagonal_up),
        ] {
            if let Some(border) = border {
                Self::write_border_element(xml, side, border)?;
            }
        }
        xml.write_event(Event::End(BytesEnd::new("w:tcBorders")))?;
        Ok(())
    }

    fn write_table_properties<T: Write>(
        xml: &mut Writer<T>,
        layout: WordTableLayout,
        width: WordTableWidth,
        format: crate::lir::WordTableFormat,
    ) -> Result<(), EmitError> {
        let (alignment, indent, direction, cell_spacing, margins, borders, shading) =
            format.into_parts();
        xml.write_event(Event::Start(BytesStart::new("w:tblPr")))?;
        if let Some(direction) = direction {
            Self::write_on_off(
                xml,
                "w:bidiVisual",
                matches!(direction, crate::lir::WordTableDirection::Rtl),
            )?;
        }
        Self::write_table_width(xml, "w:tblW", width)?;
        if let Some(alignment) = alignment {
            let value = match alignment {
                crate::lir::WordTableAlignment::Start => "start",
                crate::lir::WordTableAlignment::Center => "center",
                crate::lir::WordTableAlignment::End => "end",
            };
            Self::write_empty_value(xml, "w:jc", value)?;
        }
        if let Some(spacing) = cell_spacing {
            Self::write_table_width(xml, "w:tblCellSpacing", WordTableWidth::Twips(spacing))?;
        }
        if let Some(indent) = indent {
            Self::write_table_width(xml, "w:tblInd", WordTableWidth::Twips(indent))?;
        }
        Self::write_table_borders(xml, "w:tblBorders", borders)?;
        if let Some(shading) = shading {
            Self::write_paragraph_shading(xml, shading)?;
        }
        let layout = match layout {
            WordTableLayout::Fixed => "fixed",
            WordTableLayout::Autofit => "autofit",
        };
        let mut layout_element = BytesStart::new("w:tblLayout");
        layout_element.push_attribute(("w:type", layout));
        xml.write_event(Event::Empty(layout_element))?;
        if let Some(margins) = margins {
            Self::write_table_margins(xml, "w:tblCellMar", margins)?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:tblPr")))?;
        Ok(())
    }

    fn write_table_row_properties<T: Write>(
        xml: &mut Writer<T>,
        format: crate::lir::WordTableRowFormat,
        is_header: bool,
    ) -> Result<(), EmitError> {
        let (height, allow_split) = format.into_parts();
        if height.is_none() && allow_split.is_none() && !is_header {
            return Ok(());
        }
        xml.write_event(Event::Start(BytesStart::new("w:trPr")))?;
        if let Some(height) = height {
            let (value, rule) = match height {
                crate::lir::WordTableRowHeight::Exact(value) => (value, "exact"),
                crate::lir::WordTableRowHeight::AtLeast(value) => (value, "atLeast"),
            };
            let value = value.value().to_string();
            let mut element = BytesStart::new("w:trHeight");
            element.push_attribute(("w:val", value.as_str()));
            element.push_attribute(("w:hRule", rule));
            xml.write_event(Event::Empty(element))?;
        }
        if let Some(allow_split) = allow_split {
            Self::write_on_off(xml, "w:cantSplit", !allow_split)?;
        }
        if is_header {
            Self::write_on_off(xml, "w:tblHeader", true)?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:trPr")))?;
        Ok(())
    }

    fn write_table_cell_format<T: Write>(
        xml: &mut Writer<T>,
        format: crate::lir::WordTableCellFormat,
    ) -> Result<(), EmitError> {
        let (margins, borders, shading, vertical_alignment, text_direction, wrap, fit_text) =
            format.into_parts();
        Self::write_table_cell_borders(xml, borders)?;
        if let Some(shading) = shading {
            Self::write_paragraph_shading(xml, shading)?;
        }
        if let Some(wrap) = wrap {
            Self::write_on_off(xml, "w:noWrap", !wrap)?;
        }
        if let Some(margins) = margins {
            Self::write_table_margins(xml, "w:tcMar", margins)?;
        }
        if let Some(text_direction) = text_direction {
            let value = match text_direction {
                WordTextDirection::Horizontal => "lrTb",
                WordTextDirection::Vertical => "tbRl",
                WordTextDirection::BottomToTop => "btLr",
                WordTextDirection::HorizontalRotated => "lrTbV",
                WordTextDirection::VerticalRotated => "tbRlV",
                WordTextDirection::VerticalLeftToRightRotated => "tbLrV",
            };
            Self::write_empty_value(xml, "w:textDirection", value)?;
        }
        if let Some(fit_text) = fit_text {
            Self::write_on_off(xml, "w:tcFitText", fit_text)?;
        }
        if let Some(vertical_alignment) = vertical_alignment {
            let value = match vertical_alignment {
                crate::lir::WordTableCellVerticalAlignment::Top => "top",
                crate::lir::WordTableCellVerticalAlignment::Center => "center",
                crate::lir::WordTableCellVerticalAlignment::Bottom => "bottom",
            };
            Self::write_empty_value(xml, "w:vAlign", value)?;
        }
        Ok(())
    }

    pub(super) fn write_table<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        table: &Table,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:tbl")))?;

        Self::write_table_properties(xml, table.layout(), table.width(), table.format())?;

        xml.write_event(Event::Start(BytesStart::new("w:tblGrid")))?;
        for column in table.grid().columns() {
            let mut grid_column = BytesStart::new("w:gridCol");
            if let Some(column) = column {
                let width = column.value().to_string();
                grid_column.push_attribute(("w:w", width.as_str()));
                xml.write_event(Event::Empty(grid_column))?;
            } else {
                xml.write_event(Event::Empty(grid_column))?;
            }
        }
        xml.write_event(Event::End(BytesEnd::new("w:tblGrid")))?;

        if let Some(header) = table.header() {
            Self::write_table_row(xml, package, source, header, true)?;
        }
        for row in table.rows() {
            Self::write_table_row(xml, package, source, row, false)?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:tbl")))?;
        Ok(())
    }

    fn write_table_row<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        row: &TableRow,
        is_header: bool,
    ) -> Result<(), EmitError> {
        let control = row.control();
        if let Some(control) = control {
            xml.write_event(Event::Start(BytesStart::new("w:sdt")))?;
            Self::write_sdt_properties(xml, package, control)?;
            xml.write_event(Event::Start(BytesStart::new("w:sdtContent")))?;
        }
        xml.write_event(Event::Start(BytesStart::new("w:tr")))?;
        Self::write_table_row_properties(xml, row.format(), is_header)?;
        for cell in row.cells() {
            let cell_control = cell.control();
            if let Some(cell_control) = cell_control {
                xml.write_event(Event::Start(BytesStart::new("w:sdt")))?;
                Self::write_sdt_properties(xml, package, cell_control)?;
                xml.write_event(Event::Start(BytesStart::new("w:sdtContent")))?;
            }
            xml.write_event(Event::Start(BytesStart::new("w:tc")))?;
            xml.write_event(Event::Start(BytesStart::new("w:tcPr")))?;
            if let Some(width) = cell.width() {
                Self::write_table_width(xml, "w:tcW", width)?;
            }
            if cell.grid_span().get() > 1 {
                let span = cell.grid_span().get().to_string();
                let mut grid_span = BytesStart::new("w:gridSpan");
                grid_span.push_attribute(("w:val", span.as_str()));
                xml.write_event(Event::Empty(grid_span))?;
            }
            match cell.vertical_merge() {
                WordVerticalMerge::None => {}
                WordVerticalMerge::Restart => {
                    let mut merge = BytesStart::new("w:vMerge");
                    merge.push_attribute(("w:val", "restart"));
                    xml.write_event(Event::Empty(merge))?;
                }
                WordVerticalMerge::Continue => {
                    let mut merge = BytesStart::new("w:vMerge");
                    merge.push_attribute(("w:val", "continue"));
                    xml.write_event(Event::Empty(merge))?;
                }
            }
            Self::write_table_cell_format(xml, cell.format())?;
            xml.write_event(Event::End(BytesEnd::new("w:tcPr")))?;
            Self::write_document_blocks(xml, package, source, cell.blocks())?;
            xml.write_event(Event::End(BytesEnd::new("w:tc")))?;
            if cell_control.is_some() {
                xml.write_event(Event::End(BytesEnd::new("w:sdtContent")))?;
                xml.write_event(Event::End(BytesEnd::new("w:sdt")))?;
            }
        }
        xml.write_event(Event::End(BytesEnd::new("w:tr")))?;
        if control.is_some() {
            xml.write_event(Event::End(BytesEnd::new("w:sdtContent")))?;
            xml.write_event(Event::End(BytesEnd::new("w:sdt")))?;
        }
        Ok(())
    }
}
