use super::*;

impl<W: Write + Seek> Emitter<W> {
    pub(super) fn write_word_document(
        archive: &mut ZipWriter<W>,
        package: &PackagePlan,
        source: PartId,
        document: &WordDocument,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;

        let mut root = BytesStart::new("w:document");
        root.push_attribute(("xmlns:w", WORDPROCESSINGML_NAMESPACE));
        let mce = blocks_mce_namespaces(document.blocks());
        let has_images = document.blocks().iter().any(Self::block_has_images);
        let has_textboxes = document.blocks().iter().any(Self::block_has_textbox);
        let has_math = document.blocks().iter().any(Self::block_has_math);
        let has_external_hyperlinks = document
            .blocks()
            .iter()
            .any(Self::block_has_external_hyperlinks);
        let has_header_footer_references = document
            .final_section()
            .is_some_and(Self::section_has_header_footer_references)
            || document.blocks().iter().any(|block| match block {
                DocumentBlock::Paragraph(paragraph) => paragraph
                    .properties()
                    .section()
                    .is_some_and(Self::section_has_header_footer_references),
                DocumentBlock::Table(_)
                | DocumentBlock::InlineImage(_)
                | DocumentBlock::Textbox(_)
                | DocumentBlock::ContentControl(_) => false,
            });
        if has_images || has_header_footer_references || has_external_hyperlinks {
            root.push_attribute(("xmlns:r", OFFICE_DOCUMENT_RELATIONSHIPS_NAMESPACE));
        }
        if has_images {
            Self::write_drawing_namespaces(&mut root);
        } else if has_textboxes {
            Self::write_wordprocessing_drawing_namespaces(&mut root);
        }
        if has_textboxes {
            root.push_attribute(("xmlns:wps", WORDPROCESSING_SHAPE_NAMESPACE));
        }
        if has_math {
            root.push_attribute(("xmlns:m", OFFICE_MATH_NAMESPACE));
        }
        Self::write_mce_namespaces(&mut root, mce);
        root.push_attribute(("w:conformance", "transitional"));
        xml.write_event(Event::Start(root))?;
        xml.write_event(Event::Start(BytesStart::new("w:body")))?;

        Self::write_document_blocks(&mut xml, package, source, document.blocks())?;
        if let Some(section) = document.final_section() {
            Self::write_section_properties(&mut xml, package, section)?;
        }

        xml.write_event(Event::End(BytesEnd::new("w:body")))?;
        xml.write_event(Event::End(BytesEnd::new("w:document")))?;
        Ok(())
    }

    pub(super) fn write_header_footer(
        archive: &mut ZipWriter<W>,
        package: &PackagePlan,
        source: PartId,
        part: &HeaderFooterPart,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;
        let root_name = match part.kind() {
            HeaderFooterKind::Header => "w:hdr",
            HeaderFooterKind::Footer => "w:ftr",
        };
        let mut root = BytesStart::new(root_name);
        root.push_attribute(("xmlns:w", WORDPROCESSINGML_NAMESPACE));
        let mce = blocks_mce_namespaces(part.blocks());
        let has_images = part.blocks().iter().any(Self::block_has_images);
        let has_textboxes = part.blocks().iter().any(Self::block_has_textbox);
        let has_math = part.blocks().iter().any(Self::block_has_math);
        let has_external_hyperlinks = part
            .blocks()
            .iter()
            .any(Self::block_has_external_hyperlinks);
        if has_images || has_external_hyperlinks {
            root.push_attribute(("xmlns:r", OFFICE_DOCUMENT_RELATIONSHIPS_NAMESPACE));
        }
        if has_images {
            Self::write_drawing_namespaces(&mut root);
        } else if has_textboxes {
            Self::write_wordprocessing_drawing_namespaces(&mut root);
        }
        if has_textboxes {
            root.push_attribute(("xmlns:wps", WORDPROCESSING_SHAPE_NAMESPACE));
        }
        if has_math {
            root.push_attribute(("xmlns:m", OFFICE_MATH_NAMESPACE));
        }
        Self::write_mce_namespaces(&mut root, mce);
        xml.write_event(Event::Start(root))?;
        Self::write_document_blocks(&mut xml, package, source, part.blocks())?;
        xml.write_event(Event::End(BytesEnd::new(root_name)))?;
        Ok(())
    }

    pub(super) fn write_wordprocessing_drawing_namespaces(root: &mut BytesStart<'_>) {
        root.push_attribute(("xmlns:wp", WORDPROCESSING_DRAWING_NAMESPACE));
        root.push_attribute(("xmlns:a", DRAWINGML_NAMESPACE));
    }

    pub(super) fn write_drawing_namespaces(root: &mut BytesStart<'_>) {
        Self::write_wordprocessing_drawing_namespaces(root);
        root.push_attribute(("xmlns:pic", DRAWINGML_PICTURE_NAMESPACE));
    }

    pub(super) fn write_document_blocks<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        blocks: &[DocumentBlock],
    ) -> Result<(), EmitError> {
        for block in blocks {
            match block {
                DocumentBlock::Paragraph(paragraph) => {
                    Self::write_paragraph(xml, package, source, paragraph)?;
                }
                DocumentBlock::Table(table) => {
                    Self::write_table(xml, package, source, table)?;
                }
                DocumentBlock::InlineImage(image) => {
                    Self::write_inline_image(xml, package, source, image)?;
                }
                DocumentBlock::Textbox(textbox) => {
                    Self::write_textbox(xml, package, source, textbox)?;
                }
                DocumentBlock::ContentControl(control) => {
                    Self::write_content_control(xml, package, source, control)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn block_has_images(block: &DocumentBlock) -> bool {
        match block {
            DocumentBlock::InlineImage(_) => true,
            DocumentBlock::Table(table) => table
                .header()
                .into_iter()
                .chain(table.rows())
                .flat_map(TableRow::cells)
                .flat_map(TableCell::blocks)
                .any(Self::block_has_images),
            DocumentBlock::Textbox(textbox) => textbox.blocks().iter().any(Self::block_has_images),
            DocumentBlock::ContentControl(control) => {
                control.blocks().iter().any(Self::block_has_images)
            }
            DocumentBlock::Paragraph(paragraph) => {
                paragraph.runs().iter().any(|run| run.drawing().is_some())
            }
        }
    }

    pub(super) fn block_has_textbox(block: &DocumentBlock) -> bool {
        match block {
            DocumentBlock::Textbox(_) => true,
            DocumentBlock::Table(table) => table
                .header()
                .into_iter()
                .chain(table.rows())
                .flat_map(TableRow::cells)
                .flat_map(TableCell::blocks)
                .any(Self::block_has_textbox),
            DocumentBlock::ContentControl(control) => {
                control.blocks().iter().any(Self::block_has_textbox)
            }
            DocumentBlock::Paragraph(_) | DocumentBlock::InlineImage(_) => false,
        }
    }

    pub(super) fn block_has_math(block: &DocumentBlock) -> bool {
        match block {
            DocumentBlock::Paragraph(paragraph) => {
                paragraph.runs().iter().any(|run| run.math().is_some())
            }
            DocumentBlock::Table(table) => table
                .header()
                .into_iter()
                .chain(table.rows())
                .flat_map(TableRow::cells)
                .flat_map(TableCell::blocks)
                .any(Self::block_has_math),
            DocumentBlock::Textbox(textbox) => textbox.blocks().iter().any(Self::block_has_math),
            DocumentBlock::ContentControl(control) => {
                control.blocks().iter().any(Self::block_has_math)
            }
            DocumentBlock::InlineImage(_) => false,
        }
    }

    pub(super) fn block_has_external_hyperlinks(block: &DocumentBlock) -> bool {
        match block {
            DocumentBlock::Paragraph(paragraph) => paragraph.range_markers().iter().any(|marker| {
                matches!(
                    marker.parts().1,
                    RangeMarkerKind::HyperlinkStart(link)
                        if matches!(link.target(), WordHyperlinkTarget::External(_))
                )
            }),
            DocumentBlock::Table(table) => table
                .header()
                .into_iter()
                .chain(table.rows())
                .flat_map(TableRow::cells)
                .flat_map(TableCell::blocks)
                .any(Self::block_has_external_hyperlinks),
            DocumentBlock::Textbox(textbox) => textbox
                .blocks()
                .iter()
                .any(Self::block_has_external_hyperlinks),
            DocumentBlock::ContentControl(control) => control
                .blocks()
                .iter()
                .any(Self::block_has_external_hyperlinks),
            DocumentBlock::InlineImage(_) => false,
        }
    }
    fn section_has_header_footer_references(properties: SectionProperties) -> bool {
        properties.headers().iter().any(Option::is_some)
            || properties.footers().iter().any(Option::is_some)
    }
    pub(super) fn write_section_properties<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        properties: SectionProperties,
    ) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new("w:sectPr")))?;
        for (references, name) in [
            (properties.headers(), "w:headerReference"),
            (properties.footers(), "w:footerReference"),
        ] {
            for reference in references.iter().flatten() {
                let relationship_id = format!(
                    "rId{}",
                    package.header_footer_relationship_id(reference.handle())
                );
                let mut element = BytesStart::new(name);
                element.push_attribute(("w:type", reference.slot().as_ooxml()));
                element.push_attribute(("r:id", relationship_id.as_str()));
                xml.write_event(Event::Empty(element))?;
            }
        }
        if let Some(break_kind) = properties.break_kind() {
            let value = match break_kind {
                SectionBreakKind::NextPage => "nextPage",
                SectionBreakKind::Continuous => "continuous",
                SectionBreakKind::EvenPage => "evenPage",
                SectionBreakKind::OddPage => "oddPage",
            };
            Self::write_empty_value(xml, "w:type", value)?;
        }
        if let Some(page) = properties.page() {
            let size = page.size();
            let width = size.width().value().to_string();
            let height = size.height().value().to_string();
            let mut element = BytesStart::new("w:pgSz");
            element.push_attribute(("w:w", width.as_str()));
            element.push_attribute(("w:h", height.as_str()));
            if let Some(orientation) = size.orientation() {
                element.push_attribute((
                    "w:orient",
                    match orientation {
                        PageOrientation::Portrait => "portrait",
                        PageOrientation::Landscape => "landscape",
                    },
                ));
            }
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
            if let Some(mirror_margins) = page.mirror_margins() {
                Self::write_on_off(xml, "w:mirrorMargins", mirror_margins)?;
            }
        }
        if let Some(line_numbering) = properties.line_numbering() {
            let count_by = line_numbering.count_by().to_string();
            let start = line_numbering.start().to_string();
            let restart = match line_numbering.restart() {
                LineNumberRestart::Continuous => "continuous",
                LineNumberRestart::Page => "newPage",
                LineNumberRestart::Section => "newSection",
            };
            let distance = line_numbering
                .distance()
                .map(|value| value.value().to_string());
            let mut element = BytesStart::new("w:lnNumType");
            element.push_attribute(("w:countBy", count_by.as_str()));
            element.push_attribute(("w:start", start.as_str()));
            element.push_attribute(("w:restart", restart));
            if let Some(value) = distance.as_deref() {
                element.push_attribute(("w:distance", value));
            }
            xml.write_event(Event::Empty(element))?;
        }
        if let Some(page_numbering) = properties.page_numbering() {
            let start = page_numbering.start().map(|value| value.to_string());
            let mut element = BytesStart::new("w:pgNumType");
            if let Some(format) = page_numbering.format() {
                let value = match format {
                    PageNumberFormat::Decimal => "decimal",
                    PageNumberFormat::UpperRoman => "upperRoman",
                    PageNumberFormat::LowerRoman => "lowerRoman",
                    PageNumberFormat::UpperLetter => "upperLetter",
                    PageNumberFormat::LowerLetter => "lowerLetter",
                };
                element.push_attribute(("w:fmt", value));
            }
            if let Some(value) = start.as_deref() {
                element.push_attribute(("w:start", value));
            }
            xml.write_event(Event::Empty(element))?;
        }
        if let Some(columns) = properties.columns() {
            let count = columns.count().to_string();
            let spacing = columns.spacing().map(|value| value.value().to_string());
            let mut element = BytesStart::new("w:cols");
            element.push_attribute(("w:num", count.as_str()));
            if let Some(value) = spacing.as_deref() {
                element.push_attribute(("w:space", value));
            }
            if let Some(separator) = columns.separator() {
                element.push_attribute(("w:sep", if separator { "1" } else { "0" }));
            }
            xml.write_event(Event::Empty(element))?;
        }
        if properties.title_page() {
            xml.write_event(Event::Empty(BytesStart::new("w:titlePg")))?;
        }
        if let Some(doc_grid) = properties.doc_grid() {
            let line_pitch = doc_grid.line_pitch().map(|value| value.value().to_string());
            let char_space = doc_grid.char_space().map(|value| value.to_string());
            let mut element = BytesStart::new("w:docGrid");
            if let Some(grid_type) = doc_grid.grid_type() {
                let value = match grid_type {
                    DocumentGridType::Default => "default",
                    DocumentGridType::Lines => "lines",
                    DocumentGridType::LinesAndChars => "linesAndChars",
                    DocumentGridType::SnapToChars => "snapToChars",
                };
                element.push_attribute(("w:type", value));
            }
            if let Some(value) = line_pitch.as_deref() {
                element.push_attribute(("w:linePitch", value));
            }
            if let Some(value) = char_space.as_deref() {
                element.push_attribute(("w:charSpace", value));
            }
            xml.write_event(Event::Empty(element))?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:sectPr")))
    }
    pub(super) fn write_run<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        run: &Run,
    ) -> Result<(), EmitError> {
        Self::write_run_with_text_element(xml, package, source, run, "w:t")
    }

    pub(super) fn write_deleted_run<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        run: &Run,
    ) -> Result<(), EmitError> {
        Self::write_run_with_text_element(xml, package, source, run, "w:delText")
    }

    fn write_run_with_text_element<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        run: &Run,
        text_element: &'static str,
    ) -> Result<(), EmitError> {
        if let Some(math) = run.math() {
            return Self::write_word_math(xml, package, math, run);
        }
        if let Some(field) = run.field() {
            return Self::write_field(xml, package, source, field, run);
        }
        if let Some(reference) = run.note_reference() {
            return Self::write_note_reference_run(xml, reference, run);
        }
        if let Some(drawing) = run.drawing() {
            xml.write_event(Event::Start(BytesStart::new("w:r")))?;
            Self::write_run_properties(xml, run)?;
            Self::write_drawing_element(xml, package, source, drawing)?;
            xml.write_event(Event::End(BytesEnd::new("w:r")))?;
            return Ok(());
        }
        if let Some(line_break) = run.line_break() {
            xml.write_event(Event::Start(BytesStart::new("w:r")))?;
            Self::write_run_properties(xml, run)?;
            let mut element = BytesStart::new("w:br");
            match line_break {
                WordBreak::Page => element.push_attribute(("w:type", "page")),
                WordBreak::Column => element.push_attribute(("w:type", "column")),
                WordBreak::TextWrapping(None) => {}
                WordBreak::TextWrapping(Some(clear)) => {
                    element.push_attribute(("w:type", "textWrapping"));
                    element.push_attribute((
                        "w:clear",
                        match clear {
                            WordBreakClear::None => "none",
                            WordBreakClear::Left => "left",
                            WordBreakClear::Right => "right",
                            WordBreakClear::All => "all",
                        },
                    ));
                }
            }
            xml.write_event(Event::Empty(element))?;
            xml.write_event(Event::End(BytesEnd::new("w:r")))?;
            return Ok(());
        }
        if run.is_tab() {
            xml.write_event(Event::Start(BytesStart::new("w:r")))?;
            Self::write_run_properties(xml, run)?;
            xml.write_event(Event::Empty(BytesStart::new("w:tab")))?;
            xml.write_event(Event::End(BytesEnd::new("w:r")))?;
            return Ok(());
        }
        if let Some(symbol) = run.symbol() {
            xml.write_event(Event::Start(BytesStart::new("w:r")))?;
            Self::write_run_properties(xml, run)?;
            let mut element = BytesStart::new("w:sym");
            let char_hex = symbol.char_hex();
            element.push_attribute(("w:font", symbol.font().as_str()));
            element.push_attribute(("w:char", char_hex.as_str()));
            xml.write_event(Event::Empty(element))?;
            xml.write_event(Event::End(BytesEnd::new("w:r")))?;
            return Ok(());
        }
        xml.write_event(Event::Start(BytesStart::new("w:r")))?;
        Self::write_run_properties(xml, run)?;
        let mut text = BytesStart::new(text_element);
        if run.text().preserves_space() {
            text.push_attribute(("xml:space", "preserve"));
        }
        xml.write_event(Event::Start(text))?;
        xml.write_event(Event::Text(BytesText::new(run.text().as_str())))?;
        xml.write_event(Event::End(BytesEnd::new(text_element)))?;
        xml.write_event(Event::End(BytesEnd::new("w:r")))?;
        Ok(())
    }
    pub(super) fn write_run_properties<T: Write>(
        xml: &mut Writer<T>,
        run: &Run,
    ) -> Result<(), EmitError> {
        let character_style = run
            .character_style()
            .map(|style| Self::custom_character_style_id(style.value()));
        let direct = run.direct_properties();
        Self::write_style_run_properties(
            xml,
            direct.font(),
            direct.color(),
            character_style.as_deref(),
        )?;
        Ok(())
    }
    pub(super) fn write_field<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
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
                        Self::write_run(xml, package, source, run)?;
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
                        Self::write_run(xml, package, source, run)?;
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
        settings: &WordSettings,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;
        let mut root = BytesStart::new("w:settings");
        root.push_attribute(("xmlns:w", WORDPROCESSINGML_NAMESPACE));
        if settings.math().is_some() {
            root.push_attribute(("xmlns:m", OFFICE_MATH_NAMESPACE));
        }
        xml.write_event(Event::Start(root))?;
        if let Some(tab_stop) = settings.default_tab_stop() {
            let value = tab_stop.value().to_string();
            Self::write_empty_value(&mut xml, "w:defaultTabStop", value.as_str())?;
        }
        if settings.uses_even_and_odd_headers() {
            xml.write_event(Event::Empty(BytesStart::new("w:evenAndOddHeaders")))?;
        }
        if let Some(kerning) = settings.punctuation_kerning() {
            Self::write_on_off(&mut xml, "w:noPunctuationKerning", !kerning)?;
        }
        if let Some(compression) = settings.punctuation_compression() {
            let value = match compression {
                WordPunctuationCompression::None => "doNotCompress",
                WordPunctuationCompression::Compress => "compressPunctuation",
                WordPunctuationCompression::CompressAndKana => "compressPunctuationAndJapaneseKana",
            };
            Self::write_empty_value(&mut xml, "w:characterSpacingControl", value)?;
        }
        if settings.updates_fields_on_open() {
            Self::write_empty_value(&mut xml, "w:updateFields", "true")?;
        }
        if settings.east_asia_layout() == Some(true) {
            xml.write_event(Event::Start(BytesStart::new("w:compat")))?;
            xml.write_event(Event::Empty(BytesStart::new(
                "w:balanceSingleByteDoubleByteWidth",
            )))?;
            xml.write_event(Event::Empty(BytesStart::new("w:adjustLineHeightInTable")))?;
            xml.write_event(Event::Empty(BytesStart::new("w:useFELayout")))?;
            let mut compat_setting = BytesStart::new("w:compatSetting");
            compat_setting.push_attribute(("w:name", "compatibilityMode"));
            compat_setting.push_attribute(("w:uri", "http://schemas.microsoft.com/office/word"));
            compat_setting.push_attribute(("w:val", "15"));
            xml.write_event(Event::Empty(compat_setting))?;
            xml.write_event(Event::End(BytesEnd::new("w:compat")))?;
        }
        if let Some(math) = settings.math() {
            Self::write_math_settings(&mut xml, math)?;
        }
        if settings.latin_language().is_some() || settings.east_asia_language().is_some() {
            let mut theme_lang = BytesStart::new("w:themeFontLang");
            if let Some(latin) = settings.latin_language() {
                theme_lang.push_attribute(("w:val", latin.as_str()));
            }
            if let Some(east_asia) = settings.east_asia_language() {
                theme_lang.push_attribute(("w:eastAsia", east_asia.as_str()));
            }
            xml.write_event(Event::Empty(theme_lang))?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:settings")))?;
        Ok(())
    }

    pub(super) fn write_inline_image<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        image: &InlineImage,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:p")))?;
        if image.keep_with_next().is_some() || image.alignment().is_some() {
            xml.write_event(Event::Start(BytesStart::new("w:pPr")))?;
            if let Some(keep_with_next) = image.keep_with_next() {
                Self::write_on_off(xml, "w:keepNext", keep_with_next)?;
            }
            if let Some(alignment) = image.alignment() {
                let value = match alignment {
                    WordImageAlignment::Left => "left",
                    WordImageAlignment::Center => "center",
                    WordImageAlignment::Right => "right",
                };
                Self::write_empty_value(xml, "w:jc", value)?;
            }
            xml.write_event(Event::End(BytesEnd::new("w:pPr")))?;
        }
        xml.write_event(Event::Start(BytesStart::new("w:r")))?;
        Self::write_drawing_element(xml, package, source, image)?;
        xml.write_event(Event::End(BytesEnd::new("w:r")))?;
        xml.write_event(Event::End(BytesEnd::new("w:p")))?;
        Ok(())
    }

    fn write_drawing_element<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        image: &InlineImage,
    ) -> Result<(), EmitError> {
        let width = image.extent().width().value().to_string();
        let height = image.extent().height().value().to_string();
        let document_property_id = image.document_property_id().to_string();
        let relationship_id = format!(
            "rId{}",
            package.image_relationship_id(source, image.image())
        );
        let picture_name = format!("Picture {}", image.document_property_id());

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
        Ok(())
    }

    pub(super) fn write_textbox<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        textbox: &crate::lir::WordTextbox,
    ) -> Result<(), EmitError> {
        let document_property_id = textbox.document_property_id().to_string();
        let name = textbox.name();
        let relative_height = textbox.relative_height().to_string();
        let behind_doc = if textbox.behind_doc() { "1" } else { "0" };
        let locked = if textbox.locked() { "1" } else { "0" };
        let allow_overlap = if textbox.allow_overlap() { "1" } else { "0" };
        let width = textbox.extent().width().value().to_string();
        let height = textbox.extent().height().value().to_string();
        let x = textbox.x().value().to_string();
        let y = textbox.y().value().to_string();
        let (wrap_top, wrap_right, wrap_bottom, wrap_left) = textbox.wrap_margins().into_parts();
        let dist_t = wrap_top.value().to_string();
        let dist_r = wrap_right.value().to_string();
        let dist_b = wrap_bottom.value().to_string();
        let dist_l = wrap_left.value().to_string();
        let (body_top, body_right, body_bottom, body_left) = textbox.body_margins().into_parts();
        let t_ins = body_top.value().to_string();
        let r_ins = body_right.value().to_string();
        let b_ins = body_bottom.value().to_string();
        let l_ins = body_left.value().to_string();

        xml.write_event(Event::Start(BytesStart::new("w:p")))?;
        xml.write_event(Event::Start(BytesStart::new("w:r")))?;
        xml.write_event(Event::Start(BytesStart::new("w:drawing")))?;

        let mut anchor = BytesStart::new("wp:anchor");
        anchor.push_attribute(("distT", dist_t.as_str()));
        anchor.push_attribute(("distB", dist_b.as_str()));
        anchor.push_attribute(("distL", dist_l.as_str()));
        anchor.push_attribute(("distR", dist_r.as_str()));
        anchor.push_attribute(("simplePos", "0"));
        anchor.push_attribute(("relativeHeight", relative_height.as_str()));
        anchor.push_attribute(("behindDoc", behind_doc));
        anchor.push_attribute(("locked", locked));
        anchor.push_attribute(("layoutInCell", "1"));
        if !textbox.visible() {
            anchor.push_attribute(("hidden", "1"));
        }
        anchor.push_attribute(("allowOverlap", allow_overlap));
        xml.write_event(Event::Start(anchor))?;

        let mut simple_position = BytesStart::new("wp:simplePos");
        simple_position.push_attribute(("x", "0"));
        simple_position.push_attribute(("y", "0"));
        xml.write_event(Event::Empty(simple_position))?;

        let mut horizontal = BytesStart::new("wp:positionH");
        horizontal.push_attribute(("relativeFrom", textbox.horizontal_relative_to().as_ooxml()));
        xml.write_event(Event::Start(horizontal))?;
        xml.write_event(Event::Start(BytesStart::new("wp:posOffset")))?;
        xml.write_event(Event::Text(BytesText::new(x.as_str())))?;
        xml.write_event(Event::End(BytesEnd::new("wp:posOffset")))?;
        xml.write_event(Event::End(BytesEnd::new("wp:positionH")))?;

        let mut vertical = BytesStart::new("wp:positionV");
        vertical.push_attribute(("relativeFrom", textbox.vertical_relative_to().as_ooxml()));
        xml.write_event(Event::Start(vertical))?;
        xml.write_event(Event::Start(BytesStart::new("wp:posOffset")))?;
        xml.write_event(Event::Text(BytesText::new(y.as_str())))?;
        xml.write_event(Event::End(BytesEnd::new("wp:posOffset")))?;
        xml.write_event(Event::End(BytesEnd::new("wp:positionV")))?;

        let mut extent = BytesStart::new("wp:extent");
        extent.push_attribute(("cx", width.as_str()));
        extent.push_attribute(("cy", height.as_str()));
        xml.write_event(Event::Empty(extent))?;

        Self::write_anchor_wrap(xml, textbox)?;

        let mut properties = BytesStart::new("wp:docPr");
        properties.push_attribute(("id", document_property_id.as_str()));
        properties.push_attribute(("name", name));
        if !textbox.visible() {
            properties.push_attribute(("hidden", "1"));
        }
        xml.write_event(Event::Empty(properties))?;

        xml.write_event(Event::Start(BytesStart::new("a:graphic")))?;
        let mut graphic_data = BytesStart::new("a:graphicData");
        graphic_data.push_attribute(("uri", WORDPROCESSING_SHAPE_NAMESPACE));
        xml.write_event(Event::Start(graphic_data))?;
        xml.write_event(Event::Start(BytesStart::new("wps:wsp")))?;

        let mut non_visual = BytesStart::new("wps:cNvPr");
        non_visual.push_attribute(("id", document_property_id.as_str()));
        non_visual.push_attribute(("name", name));
        if !textbox.visible() {
            non_visual.push_attribute(("hidden", "1"));
        }
        xml.write_event(Event::Empty(non_visual))?;

        let mut shape_properties = BytesStart::new("wps:cNvSpPr");
        shape_properties.push_attribute(("txBox", "1"));
        if textbox.lock_position() || textbox.lock_size() {
            xml.write_event(Event::Start(shape_properties))?;
            let mut locks = BytesStart::new("a:spLocks");
            if textbox.lock_position() {
                locks.push_attribute(("noMove", "1"));
            }
            if textbox.lock_size() {
                locks.push_attribute(("noResize", "1"));
            }
            xml.write_event(Event::Empty(locks))?;
            xml.write_event(Event::End(BytesEnd::new("wps:cNvSpPr")))?;
        } else {
            xml.write_event(Event::Empty(shape_properties))?;
        }

        xml.write_event(Event::Start(BytesStart::new("wps:spPr")))?;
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
        match textbox.fill() {
            crate::lir::WordTextboxFill::None => {
                xml.write_event(Event::Empty(BytesStart::new("a:noFill")))?;
            }
            crate::lir::WordTextboxFill::Solid(color) => {
                xml.write_event(Event::Start(BytesStart::new("a:solidFill")))?;
                let rgb = format!("{:06X}", color.value());
                let mut srgb = BytesStart::new("a:srgbClr");
                srgb.push_attribute(("val", rgb.as_str()));
                xml.write_event(Event::Empty(srgb))?;
                xml.write_event(Event::End(BytesEnd::new("a:solidFill")))?;
            }
        }
        match textbox.border() {
            crate::lir::WordTextboxBorder::None => {
                xml.write_event(Event::Start(BytesStart::new("a:ln")))?;
                xml.write_event(Event::Empty(BytesStart::new("a:noFill")))?;
                xml.write_event(Event::End(BytesEnd::new("a:ln")))?;
            }
            crate::lir::WordTextboxBorder::Solid { color, width } => {
                let width_emu = width.value().to_string();
                let mut line = BytesStart::new("a:ln");
                line.push_attribute(("w", width_emu.as_str()));
                xml.write_event(Event::Start(line))?;
                xml.write_event(Event::Start(BytesStart::new("a:solidFill")))?;
                let rgb = format!("{:06X}", color.value());
                let mut srgb = BytesStart::new("a:srgbClr");
                srgb.push_attribute(("val", rgb.as_str()));
                xml.write_event(Event::Empty(srgb))?;
                xml.write_event(Event::End(BytesEnd::new("a:solidFill")))?;
                xml.write_event(Event::End(BytesEnd::new("a:ln")))?;
            }
        }
        xml.write_event(Event::End(BytesEnd::new("wps:spPr")))?;

        xml.write_event(Event::Start(BytesStart::new("wps:txbx")))?;
        xml.write_event(Event::Start(BytesStart::new("w:txbxContent")))?;
        Self::write_document_blocks(xml, package, source, textbox.blocks())?;
        xml.write_event(Event::End(BytesEnd::new("w:txbxContent")))?;
        xml.write_event(Event::End(BytesEnd::new("wps:txbx")))?;

        let mut body = BytesStart::new("wps:bodyPr");
        if let Some(direction) = textbox.text_direction() {
            body.push_attribute(("vert", direction.as_ooxml()));
        }
        body.push_attribute(("lIns", l_ins.as_str()));
        body.push_attribute(("tIns", t_ins.as_str()));
        body.push_attribute(("rIns", r_ins.as_str()));
        body.push_attribute(("bIns", b_ins.as_str()));
        if let Some(alignment) = textbox.vertical_alignment() {
            body.push_attribute(("anchor", alignment.as_ooxml()));
        }
        xml.write_event(Event::Empty(body))?;

        xml.write_event(Event::End(BytesEnd::new("wps:wsp")))?;
        xml.write_event(Event::End(BytesEnd::new("a:graphicData")))?;
        xml.write_event(Event::End(BytesEnd::new("a:graphic")))?;
        xml.write_event(Event::End(BytesEnd::new("wp:anchor")))?;
        xml.write_event(Event::End(BytesEnd::new("w:drawing")))?;
        xml.write_event(Event::End(BytesEnd::new("w:r")))?;
        xml.write_event(Event::End(BytesEnd::new("w:p")))?;
        Ok(())
    }

    fn write_anchor_wrap<T: Write>(
        xml: &mut Writer<T>,
        textbox: &crate::lir::WordTextbox,
    ) -> Result<(), EmitError> {
        let width = textbox.extent().width().value().to_string();
        let height = textbox.extent().height().value().to_string();
        match textbox.wrap() {
            crate::lir::WordTextboxWrap::None => {
                xml.write_event(Event::Empty(BytesStart::new("wp:wrapNone")))?;
            }
            crate::lir::WordTextboxWrap::Square => {
                let mut wrap = BytesStart::new("wp:wrapSquare");
                wrap.push_attribute(("wrapText", "bothSides"));
                xml.write_event(Event::Empty(wrap))?;
            }
            crate::lir::WordTextboxWrap::TopAndBottom => {
                xml.write_event(Event::Empty(BytesStart::new("wp:wrapTopAndBottom")))?;
            }
            crate::lir::WordTextboxWrap::Tight | crate::lir::WordTextboxWrap::Through => {
                let element = match textbox.wrap() {
                    crate::lir::WordTextboxWrap::Tight => "wp:wrapTight",
                    _ => "wp:wrapThrough",
                };
                let mut wrap = BytesStart::new(element);
                wrap.push_attribute(("wrapText", "bothSides"));
                xml.write_event(Event::Start(wrap))?;
                xml.write_event(Event::Start(BytesStart::new("wp:wrapPolygon")))?;
                let mut start = BytesStart::new("wp:start");
                start.push_attribute(("x", "0"));
                start.push_attribute(("y", "0"));
                xml.write_event(Event::Empty(start))?;
                let points = [
                    (width.as_str(), "0"),
                    (width.as_str(), height.as_str()),
                    ("0", height.as_str()),
                    ("0", "0"),
                ];
                for (x, y) in points {
                    let mut line = BytesStart::new("wp:lineTo");
                    line.push_attribute(("x", x));
                    line.push_attribute(("y", y));
                    xml.write_event(Event::Empty(line))?;
                }
                xml.write_event(Event::End(BytesEnd::new("wp:wrapPolygon")))?;
                xml.write_event(Event::End(BytesEnd::new(element)))?;
            }
        }
        Ok(())
    }
}
