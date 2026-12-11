use super::*;

impl<W: Write + Seek> Emitter<W> {
    pub(super) fn write_word_numbering(
        archive: &mut ZipWriter<W>,
        numbering: &WordNumbering,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;

        let mut root = BytesStart::new("w:numbering");
        root.push_attribute(("xmlns:w", WORDPROCESSINGML_NAMESPACE));
        xml.write_event(Event::Start(root))?;

        for definition in numbering.definitions() {
            let abstract_id = definition.id().value().to_string();
            let mut abstract_number = BytesStart::new("w:abstractNum");
            abstract_number.push_attribute(("w:abstractNumId", abstract_id.as_str()));
            xml.write_event(Event::Start(abstract_number))?;
            let multi_level_type = if definition.is_multilevel() {
                "multilevel"
            } else {
                "singleLevel"
            };
            Self::write_empty_value(&mut xml, "w:multiLevelType", multi_level_type)?;

            for level in definition.levels() {
                let ilvl = level.level().to_string();
                let mut level_element = BytesStart::new("w:lvl");
                level_element.push_attribute(("w:ilvl", ilvl.as_str()));
                xml.write_event(Event::Start(level_element))?;

                let start = level.start().to_string();
                Self::write_empty_value(&mut xml, "w:start", start.as_str())?;
                Self::write_empty_value(&mut xml, "w:numFmt", level.format().as_ooxml_val())?;
                if let Some(restart) = level.restart() {
                    let restart_value = restart.ooxml_value().to_string();
                    Self::write_empty_value(&mut xml, "w:lvlRestart", restart_value.as_str())?;
                }
                if let Some(heading_level) = level.paragraph_style() {
                    let style_id = format!("Heading{heading_level}");
                    Self::write_empty_value(&mut xml, "w:pStyle", style_id.as_str())?;
                }
                if let Some(suffix) = level.suffix() {
                    Self::write_empty_value(&mut xml, "w:suff", suffix.as_ooxml_val())?;
                }
                Self::write_empty_value(&mut xml, "w:lvlText", level.text())?;
                Self::write_empty_value(&mut xml, "w:lvlJc", level.alignment().as_ooxml_val())?;

                if let Some(indentation) = level.indentation() {
                    let left = indentation.left().value().to_string();
                    xml.write_event(Event::Start(BytesStart::new("w:pPr")))?;
                    xml.write_event(Event::Start(BytesStart::new("w:tabs")))?;
                    let mut tab = BytesStart::new("w:tab");
                    tab.push_attribute(("w:val", "num"));
                    tab.push_attribute(("w:pos", left.as_str()));
                    xml.write_event(Event::Empty(tab))?;
                    xml.write_event(Event::End(BytesEnd::new("w:tabs")))?;
                    let mut ind = BytesStart::new("w:ind");
                    ind.push_attribute(("w:left", left.as_str()));
                    let hanging = indentation.hanging().value();
                    let hanging_text = hanging.to_string();
                    if hanging > 0 {
                        ind.push_attribute(("w:hanging", hanging_text.as_str()));
                    }
                    xml.write_event(Event::Empty(ind))?;
                    xml.write_event(Event::End(BytesEnd::new("w:pPr")))?;
                }

                xml.write_event(Event::End(BytesEnd::new("w:lvl")))?;
            }
            xml.write_event(Event::End(BytesEnd::new("w:abstractNum")))?;
        }

        for instance in numbering.instances() {
            let number_id = instance.id().value().to_string();
            let mut number = BytesStart::new("w:num");
            number.push_attribute(("w:numId", number_id.as_str()));
            xml.write_event(Event::Start(number))?;
            let definition = instance.definition().value().to_string();
            Self::write_empty_value(&mut xml, "w:abstractNumId", definition.as_str())?;
            for level_override in instance.level_overrides() {
                let ilvl = level_override.level().to_string();
                let mut override_element = BytesStart::new("w:lvlOverride");
                override_element.push_attribute(("w:ilvl", ilvl.as_str()));
                xml.write_event(Event::Start(override_element))?;
                let start = level_override.start().to_string();
                Self::write_empty_value(&mut xml, "w:startOverride", start.as_str())?;
                xml.write_event(Event::End(BytesEnd::new("w:lvlOverride")))?;
            }
            xml.write_event(Event::End(BytesEnd::new("w:num")))?;
        }

        xml.write_event(Event::End(BytesEnd::new("w:numbering")))?;
        Ok(())
    }
}
