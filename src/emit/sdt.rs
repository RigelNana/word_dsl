use super::*;

impl<W: Write + Seek> Emitter<W> {
    /// Writes a block-level `w:sdt` wrapping its owned body children.
    pub(super) fn write_content_control<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        control: &WordContentControl,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:sdt")))?;
        Self::write_sdt_properties(xml, package, control.properties())?;
        xml.write_event(Event::Start(BytesStart::new("w:sdtContent")))?;
        Self::write_document_blocks(xml, package, source, control.blocks())?;
        xml.write_event(Event::End(BytesEnd::new("w:sdtContent")))?;
        xml.write_event(Event::End(BytesEnd::new("w:sdt")))?;
        Ok(())
    }

    /// Writes the canonical schema-order `w:sdtPr` properties and kind child.
    pub(super) fn write_sdt_properties<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        properties: &WordContentControlProperties,
    ) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new("w:sdtPr")))?;

        if let Some(alias) = properties.alias() {
            Self::write_empty_value(xml, "w:alias", alias)?;
        }
        if let Some(tag) = properties.tag() {
            Self::write_empty_value(xml, "w:tag", tag)?;
        }
        let id = properties.id().to_string();
        Self::write_empty_value(xml, "w:id", id.as_str())?;
        if let Some(lock) = properties.lock().as_ooxml() {
            Self::write_empty_value(xml, "w:lock", lock)?;
        }
        if let Some(placeholder) = properties.placeholder() {
            xml.write_event(Event::Start(BytesStart::new("w:placeholder")))?;
            Self::write_empty_value(xml, "w:docPart", placeholder)?;
            xml.write_event(Event::End(BytesEnd::new("w:placeholder")))?;
        }
        if properties.temporary() {
            xml.write_event(Event::Empty(BytesStart::new("w:temporary")))?;
        }
        if let Some(binding) = properties.binding() {
            let mut element = BytesStart::new("w:dataBinding");
            element.push_attribute(("w:storeItemID", package.custom_xml_item_id(binding.store())));
            element.push_attribute(("w:xpath", binding.xpath()));
            if let Some(prefix_mappings) = binding.prefix_mappings() {
                element.push_attribute(("w:prefixMappings", prefix_mappings));
            }
            xml.write_event(Event::Empty(element))?;
        }
        if let Some(color) = properties.color() {
            let value = format!("{:06X}", color.value());
            let mut element = BytesStart::new("w15:color");
            element.push_attribute(("w:val", value.as_str()));
            xml.write_event(Event::Empty(element))?;
        }
        if let Some(appearance) = properties.appearance() {
            let mut element = BytesStart::new("w15:appearance");
            element.push_attribute(("w15:val", appearance.as_ooxml()));
            xml.write_event(Event::Empty(element))?;
        }
        Self::write_content_control_kind(xml, properties.kind())?;

        xml.write_event(Event::End(BytesEnd::new("w:sdtPr")))?;
        Ok(())
    }

    fn write_content_control_kind<T: Write>(
        xml: &mut Writer<T>,
        kind: &WordContentControlKind,
    ) -> io::Result<()> {
        match kind {
            WordContentControlKind::RichText { .. } => {
                xml.write_event(Event::Empty(BytesStart::new("w:richText")))?;
            }
            WordContentControlKind::PlainText { multiline } => {
                let mut element = BytesStart::new("w:text");
                if *multiline {
                    element.push_attribute(("w:multiLine", "1"));
                }
                xml.write_event(Event::Empty(element))?;
            }
            WordContentControlKind::ComboBox { items, last_value } => {
                Self::write_choice_kind(xml, "w:comboBox", items, last_value)?;
            }
            WordContentControlKind::DropDownList { items, last_value } => {
                Self::write_choice_kind(xml, "w:dropDownList", items, last_value)?;
            }
            WordContentControlKind::Date {
                full_date,
                date_format,
                language,
            } => {
                let mut element = BytesStart::new("w:date");
                if let Some(full_date) = full_date {
                    element.push_attribute(("w:fullDate", full_date.as_str()));
                }
                xml.write_event(Event::Start(element))?;
                if let Some(date_format) = date_format {
                    Self::write_empty_value(xml, "w:dateFormat", date_format)?;
                }
                if let Some(language) = language {
                    Self::write_empty_value(xml, "w:lid", language)?;
                }
                xml.write_event(Event::End(BytesEnd::new("w:date")))?;
            }
            WordContentControlKind::Picture => {
                xml.write_event(Event::Empty(BytesStart::new("w:picture")))?;
            }
            WordContentControlKind::Group => {
                xml.write_event(Event::Empty(BytesStart::new("w:group")))?;
            }
            WordContentControlKind::Equation => {
                xml.write_event(Event::Empty(BytesStart::new("w:equation")))?;
            }
            WordContentControlKind::Citation => {
                xml.write_event(Event::Empty(BytesStart::new("w:citation")))?;
            }
            WordContentControlKind::Bibliography => {
                xml.write_event(Event::Empty(BytesStart::new("w:bibliography")))?;
            }
            WordContentControlKind::RepeatingSectionItem => {
                xml.write_event(Event::Empty(BytesStart::new("w15:repeatingSectionItem")))?;
            }
            WordContentControlKind::Checkbox {
                checked,
                checked_symbol,
                checked_font,
                unchecked_symbol,
                unchecked_font,
            } => {
                xml.write_event(Event::Start(BytesStart::new("w14:checkbox")))?;
                if let Some(checked) = checked {
                    let mut element = BytesStart::new("w14:checked");
                    element.push_attribute(("w14:val", if *checked { "1" } else { "0" }));
                    xml.write_event(Event::Empty(element))?;
                }
                if let Some(symbol) = checked_symbol {
                    let value = format!("{:04X}", *symbol as u32);
                    let mut element = BytesStart::new("w14:checkedState");
                    if let Some(font) = checked_font {
                        element.push_attribute(("w14:font", font.as_str()));
                    }
                    element.push_attribute(("w14:val", value.as_str()));
                    xml.write_event(Event::Empty(element))?;
                }
                if let Some(symbol) = unchecked_symbol {
                    let value = format!("{:04X}", *symbol as u32);
                    let mut element = BytesStart::new("w14:uncheckedState");
                    if let Some(font) = unchecked_font {
                        element.push_attribute(("w14:font", font.as_str()));
                    }
                    element.push_attribute(("w14:val", value.as_str()));
                    xml.write_event(Event::Empty(element))?;
                }
                xml.write_event(Event::End(BytesEnd::new("w14:checkbox")))?;
            }
            WordContentControlKind::BuildingBlock {
                gallery, category, ..
            } => {
                xml.write_event(Event::Start(BytesStart::new("w:docPartObj")))?;
                if let Some(gallery) = gallery {
                    Self::write_empty_value(xml, "w:docPartGallery", gallery)?;
                }
                if let Some(category) = category {
                    Self::write_empty_value(xml, "w:docPartCategory", category)?;
                }
                xml.write_event(Event::End(BytesEnd::new("w:docPartObj")))?;
            }
            WordContentControlKind::RepeatingSection {
                section_title,
                allow_insert_delete,
            } => {
                xml.write_event(Event::Start(BytesStart::new("w15:repeatingSection")))?;
                if let Some(section_title) = section_title {
                    Self::write_empty_value(xml, "w15:sectionTitle", section_title)?;
                }
                if let Some(allow_insert_delete) = allow_insert_delete {
                    let mut element = BytesStart::new("w15:doNotAllowInsertDeleteSection");
                    element.push_attribute(("w:val", if *allow_insert_delete { "0" } else { "1" }));
                    xml.write_event(Event::Empty(element))?;
                }
                xml.write_event(Event::End(BytesEnd::new("w15:repeatingSection")))?;
            }
        }
        Ok(())
    }

    fn write_choice_kind<T: Write>(
        xml: &mut Writer<T>,
        element_name: &'static str,
        items: &[WordChoiceItem],
        last_value: &Option<String>,
    ) -> io::Result<()> {
        let mut element = BytesStart::new(element_name);
        if let Some(last_value) = last_value {
            element.push_attribute(("w:lastValue", last_value.as_str()));
        }
        xml.write_event(Event::Start(element))?;
        for item in items {
            let mut list_item = BytesStart::new("w:listItem");
            if let Some(display) = item.display() {
                list_item.push_attribute(("w:displayText", display));
            }
            list_item.push_attribute(("w:value", item.value()));
            xml.write_event(Event::Empty(list_item))?;
        }
        xml.write_event(Event::End(BytesEnd::new(element_name)))?;
        Ok(())
    }

    /// Declares MCE namespaces on a story root only when extension markup occurs.
    pub(super) fn write_mce_namespaces(root: &mut BytesStart<'_>, mce: MceNamespaces) {
        if mce.is_empty() {
            return;
        }
        root.push_attribute(("xmlns:mc", MARKUP_COMPATIBILITY_NAMESPACE));
        if mce.w14 {
            root.push_attribute(("xmlns:w14", WORDPROCESSING_2010_NAMESPACE));
        }
        if mce.w15 {
            root.push_attribute(("xmlns:w15", WORDPROCESSING_2012_NAMESPACE));
        }
        root.push_attribute(("mc:Ignorable", mce.ignorable()));
    }
}
