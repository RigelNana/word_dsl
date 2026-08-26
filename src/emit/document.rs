use super::*;

impl<W: Write + Seek> Emitter<W> {
    pub(super) fn write_word_document(
        archive: &mut ZipWriter<W>,
        package: &PackagePlan,
        document: &WordDocument,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;

        let mut root = BytesStart::new("w:document");
        root.push_attribute(("xmlns:w", WORDPROCESSINGML_NAMESPACE));
        if document
            .blocks()
            .iter()
            .any(|block| matches!(block, DocumentBlock::InlineImage(_)))
        {
            root.push_attribute(("xmlns:r", OFFICE_DOCUMENT_RELATIONSHIPS_NAMESPACE));
            root.push_attribute(("xmlns:wp", WORDPROCESSING_DRAWING_NAMESPACE));
            root.push_attribute(("xmlns:a", DRAWINGML_NAMESPACE));
            root.push_attribute(("xmlns:pic", DRAWINGML_PICTURE_NAMESPACE));
        }
        root.push_attribute(("w:conformance", "transitional"));
        xml.write_event(Event::Start(root))?;
        xml.write_event(Event::Start(BytesStart::new("w:body")))?;

        for block in document.blocks() {
            match block {
                DocumentBlock::Paragraph(paragraph) => {
                    Self::write_paragraph(&mut xml, paragraph)?;
                }
                DocumentBlock::Table(table) => Self::write_table(&mut xml, table)?,
                DocumentBlock::InlineImage(image) => {
                    Self::write_inline_image(&mut xml, package, image)?;
                }
            }
        }
        if let Some(section) = document.final_section() {
            Self::write_section_properties(&mut xml, section)?;
        }

        xml.write_event(Event::End(BytesEnd::new("w:body")))?;
        xml.write_event(Event::End(BytesEnd::new("w:document")))?;
        Ok(())
    }
    pub(super) fn write_section_properties<T: Write>(
        xml: &mut Writer<T>,
        properties: SectionProperties,
    ) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new("w:sectPr")))?;
        if let Some(SectionBreakKind::NextPage) = properties.break_kind() {
            Self::write_empty_value(xml, "w:type", "nextPage")?;
        }
        if let Some(page) = properties.page() {
            let size = page.size();
            let width = size.width().value().to_string();
            let height = size.height().value().to_string();
            let mut element = BytesStart::new("w:pgSz");
            element.push_attribute(("w:w", width.as_str()));
            element.push_attribute(("w:h", height.as_str()));
            xml.write_event(Event::Empty(element))?;

            let margins = page.margins();
            let top = margins.top().value().to_string();
            let right = margins.right().value().to_string();
            let bottom = margins.bottom().value().to_string();
            let left = margins.left().value().to_string();
            let header = margins.header().value().to_string();
            let footer = margins.footer().value().to_string();
            let gutter = margins.gutter().value().to_string();
            let mut element = BytesStart::new("w:pgMar");
            element.push_attribute(("w:top", top.as_str()));
            element.push_attribute(("w:right", right.as_str()));
            element.push_attribute(("w:bottom", bottom.as_str()));
            element.push_attribute(("w:left", left.as_str()));
            element.push_attribute(("w:header", header.as_str()));
            element.push_attribute(("w:footer", footer.as_str()));
            element.push_attribute(("w:gutter", gutter.as_str()));
            xml.write_event(Event::Empty(element))?;
        }
        if let Some(columns) = properties.columns() {
            let count = columns.count().to_string();
            let mut element = BytesStart::new("w:cols");
            element.push_attribute(("w:num", count.as_str()));
            xml.write_event(Event::Empty(element))?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:sectPr")))
    }
    pub(super) fn write_run<T: Write>(xml: &mut Writer<T>, run: &Run) -> Result<(), EmitError> {
        if let Some(field) = run.field() {
            return Self::write_field(xml, field, run);
        }
        Self::write_text_run(xml, run)
    }
    pub(super) fn write_text_run<T: Write>(
        xml: &mut Writer<T>,
        run: &Run,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:r")))?;
        Self::write_run_properties(xml, run)?;
        let mut text = BytesStart::new("w:t");
        if run.text().preserves_space() {
            text.push_attribute(("xml:space", "preserve"));
        }
        xml.write_event(Event::Start(text))?;
        xml.write_event(Event::Text(BytesText::new(run.text().as_str())))?;
        xml.write_event(Event::End(BytesEnd::new("w:t")))?;
        xml.write_event(Event::End(BytesEnd::new("w:r")))?;
        Ok(())
    }
    pub(super) fn write_run_properties<T: Write>(
        xml: &mut Writer<T>,
        run: &Run,
    ) -> Result<(), EmitError> {
        if run.is_bold()
            || run.is_italic()
            || run.is_underlined()
            || run.is_superscript()
            || run.is_subscript()
            || run.is_strikethrough()
        {
            xml.write_event(Event::Start(BytesStart::new("w:rPr")))?;
            if run.is_bold() {
                xml.write_event(Event::Empty(BytesStart::new("w:b")))?;
            }
            if run.is_italic() {
                xml.write_event(Event::Empty(BytesStart::new("w:i")))?;
            }
            if run.is_strikethrough() {
                xml.write_event(Event::Empty(BytesStart::new("w:strike")))?;
            }
            if run.is_underlined() {
                Self::write_empty_value(xml, "w:u", "single")?;
            }
            if run.is_superscript() {
                Self::write_empty_value(xml, "w:vertAlign", "superscript")?;
            } else if run.is_subscript() {
                Self::write_empty_value(xml, "w:vertAlign", "subscript")?;
            }
            xml.write_event(Event::End(BytesEnd::new("w:rPr")))?;
        }
        Ok(())
    }
    pub(super) fn write_field<T: Write>(
        xml: &mut Writer<T>,
        field: &WordField,
        formatting: &Run,
    ) -> Result<(), EmitError> {
        match field.representation() {
            FieldRepresentation::Simple => {
                let mut element = BytesStart::new("w:fldSimple");
                element.push_attribute(("w:instr", field.instruction()));
                if field.is_locked() {
                    element.push_attribute(("w:fldLock", "true"));
                }
                if field.is_dirty() {
                    element.push_attribute(("w:dirty", "true"));
                }
                xml.write_event(Event::Start(element))?;
                if let Some(cached_result) = field.cached_result() {
                    for run in cached_result {
                        Self::write_run(xml, run)?;
                    }
                } else if formatting.is_bold() || formatting.is_italic() {
                    xml.write_event(Event::Start(BytesStart::new("w:r")))?;
                    Self::write_run_properties(xml, formatting)?;
                    xml.write_event(Event::End(BytesEnd::new("w:r")))?;
                }
                xml.write_event(Event::End(BytesEnd::new("w:fldSimple")))?;
            }
            FieldRepresentation::Complex => {
                Self::write_field_character_run(xml, "begin", field, formatting)?;

                xml.write_event(Event::Start(BytesStart::new("w:r")))?;
                Self::write_run_properties(xml, formatting)?;
                let mut instruction = BytesStart::new("w:instrText");
                instruction.push_attribute(("xml:space", "preserve"));
                xml.write_event(Event::Start(instruction))?;
                xml.write_event(Event::Text(BytesText::new(field.instruction())))?;
                xml.write_event(Event::End(BytesEnd::new("w:instrText")))?;
                xml.write_event(Event::End(BytesEnd::new("w:r")))?;

                Self::write_field_character_run(xml, "separate", field, formatting)?;
                if let Some(cached_result) = field.cached_result() {
                    for run in cached_result {
                        Self::write_run(xml, run)?;
                    }
                }
                Self::write_field_character_run(xml, "end", field, formatting)?;
            }
        }
        Ok(())
    }
    pub(super) fn write_field_character_run<T: Write>(
        xml: &mut Writer<T>,
        kind: &str,
        field: &WordField,
        formatting: &Run,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:r")))?;
        Self::write_run_properties(xml, formatting)?;
        let mut character = BytesStart::new("w:fldChar");
        character.push_attribute(("w:fldCharType", kind));
        if kind == "begin" {
            if field.is_locked() {
                character.push_attribute(("w:fldLock", "true"));
            }
            if field.is_dirty() {
                character.push_attribute(("w:dirty", "true"));
            }
        }
        xml.write_event(Event::Empty(character))?;
        xml.write_event(Event::End(BytesEnd::new("w:r")))?;
        Ok(())
    }
    pub(super) fn write_word_settings(
        archive: &mut ZipWriter<W>,
        settings: WordSettings,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;
        let mut root = BytesStart::new("w:settings");
        root.push_attribute(("xmlns:w", WORDPROCESSINGML_NAMESPACE));
        xml.write_event(Event::Start(root))?;
        if settings.updates_fields_on_open() {
            Self::write_empty_value(&mut xml, "w:updateFields", "true")?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:settings")))?;
        Ok(())
    }
    pub(super) fn write_inline_image<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        image: &InlineImage,
    ) -> Result<(), EmitError> {
        let width = image.extent().width().value().to_string();
        let height = image.extent().height().value().to_string();
        let document_property_id = image.document_property_id().to_string();
        let relationship_id = format!("rId{}", package.image_relationship_id(image.image()));
        let picture_name = format!("Picture {}", image.document_property_id());

        xml.write_event(Event::Start(BytesStart::new("w:p")))?;
        xml.write_event(Event::Start(BytesStart::new("w:r")))?;
        xml.write_event(Event::Start(BytesStart::new("w:drawing")))?;

        let mut inline = BytesStart::new("wp:inline");
        inline.push_attribute(("distT", "0"));
        inline.push_attribute(("distB", "0"));
        inline.push_attribute(("distL", "0"));
        inline.push_attribute(("distR", "0"));
        xml.write_event(Event::Start(inline))?;

        let mut extent = BytesStart::new("wp:extent");
        extent.push_attribute(("cx", width.as_str()));
        extent.push_attribute(("cy", height.as_str()));
        xml.write_event(Event::Empty(extent))?;

        let mut properties = BytesStart::new("wp:docPr");
        properties.push_attribute(("id", document_property_id.as_str()));
        properties.push_attribute(("name", picture_name.as_str()));
        properties.push_attribute(("descr", image.alt_text().as_str()));
        xml.write_event(Event::Empty(properties))?;

        xml.write_event(Event::Start(BytesStart::new("wp:cNvGraphicFramePr")))?;
        let mut frame_locks = BytesStart::new("a:graphicFrameLocks");
        frame_locks.push_attribute(("noChangeAspect", "1"));
        xml.write_event(Event::Empty(frame_locks))?;
        xml.write_event(Event::End(BytesEnd::new("wp:cNvGraphicFramePr")))?;

        xml.write_event(Event::Start(BytesStart::new("a:graphic")))?;
        let mut graphic_data = BytesStart::new("a:graphicData");
        graphic_data.push_attribute(("uri", DRAWINGML_PICTURE_URI));
        xml.write_event(Event::Start(graphic_data))?;
        xml.write_event(Event::Start(BytesStart::new("pic:pic")))?;

        xml.write_event(Event::Start(BytesStart::new("pic:nvPicPr")))?;
        let mut non_visual = BytesStart::new("pic:cNvPr");
        non_visual.push_attribute(("id", document_property_id.as_str()));
        non_visual.push_attribute(("name", picture_name.as_str()));
        non_visual.push_attribute(("descr", image.alt_text().as_str()));
        xml.write_event(Event::Empty(non_visual))?;
        xml.write_event(Event::Empty(BytesStart::new("pic:cNvPicPr")))?;
        xml.write_event(Event::End(BytesEnd::new("pic:nvPicPr")))?;

        xml.write_event(Event::Start(BytesStart::new("pic:blipFill")))?;
        let mut blip = BytesStart::new("a:blip");
        blip.push_attribute(("r:embed", relationship_id.as_str()));
        xml.write_event(Event::Empty(blip))?;
        xml.write_event(Event::Start(BytesStart::new("a:stretch")))?;
        xml.write_event(Event::Empty(BytesStart::new("a:fillRect")))?;
        xml.write_event(Event::End(BytesEnd::new("a:stretch")))?;
        xml.write_event(Event::End(BytesEnd::new("pic:blipFill")))?;

        xml.write_event(Event::Start(BytesStart::new("pic:spPr")))?;
        xml.write_event(Event::Start(BytesStart::new("a:xfrm")))?;
        let mut offset = BytesStart::new("a:off");
        offset.push_attribute(("x", "0"));
        offset.push_attribute(("y", "0"));
        xml.write_event(Event::Empty(offset))?;
        let mut transform_extent = BytesStart::new("a:ext");
        transform_extent.push_attribute(("cx", width.as_str()));
        transform_extent.push_attribute(("cy", height.as_str()));
        xml.write_event(Event::Empty(transform_extent))?;
        xml.write_event(Event::End(BytesEnd::new("a:xfrm")))?;
        let mut geometry = BytesStart::new("a:prstGeom");
        geometry.push_attribute(("prst", "rect"));
        xml.write_event(Event::Start(geometry))?;
        xml.write_event(Event::Empty(BytesStart::new("a:avLst")))?;
        xml.write_event(Event::End(BytesEnd::new("a:prstGeom")))?;
        xml.write_event(Event::End(BytesEnd::new("pic:spPr")))?;

        xml.write_event(Event::End(BytesEnd::new("pic:pic")))?;
        xml.write_event(Event::End(BytesEnd::new("a:graphicData")))?;
        xml.write_event(Event::End(BytesEnd::new("a:graphic")))?;
        xml.write_event(Event::End(BytesEnd::new("wp:inline")))?;
        xml.write_event(Event::End(BytesEnd::new("w:drawing")))?;
        xml.write_event(Event::End(BytesEnd::new("w:r")))?;
        xml.write_event(Event::End(BytesEnd::new("w:p")))?;
        Ok(())
    }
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

    pub(super) fn write_table<T: Write>(
        xml: &mut Writer<T>,
        table: &Table,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:tbl")))?;

        xml.write_event(Event::Start(BytesStart::new("w:tblPr")))?;
        Self::write_table_width(xml, "w:tblW", table.width())?;
        let layout = match table.layout() {
            WordTableLayout::Fixed => "fixed",
            WordTableLayout::Autofit => "autofit",
        };
        let mut layout_element = BytesStart::new("w:tblLayout");
        layout_element.push_attribute(("w:type", layout));
        xml.write_event(Event::Empty(layout_element))?;
        xml.write_event(Event::End(BytesEnd::new("w:tblPr")))?;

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
            Self::write_table_row(xml, header, true)?;
        }
        for row in table.rows() {
            Self::write_table_row(xml, row, false)?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:tbl")))?;
        Ok(())
    }
    pub(super) fn write_table_row<T: Write>(
        xml: &mut Writer<T>,
        row: &TableRow,
        is_header: bool,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:tr")))?;
        if is_header {
            xml.write_event(Event::Start(BytesStart::new("w:trPr")))?;
            xml.write_event(Event::Empty(BytesStart::new("w:tblHeader")))?;
            xml.write_event(Event::End(BytesEnd::new("w:trPr")))?;
        }
        for cell in row.cells() {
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
            xml.write_event(Event::End(BytesEnd::new("w:tcPr")))?;
            Self::write_paragraph(xml, cell.paragraph())?;
            xml.write_event(Event::End(BytesEnd::new("w:tc")))?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:tr")))?;
        Ok(())
    }
}
