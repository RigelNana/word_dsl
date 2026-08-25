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
            Self::write_empty_value(&mut xml, "w:multiLevelType", "singleLevel")?;

            let mut level = BytesStart::new("w:lvl");
            level.push_attribute(("w:ilvl", "0"));
            xml.write_event(Event::Start(level))?;
            Self::write_empty_value(&mut xml, "w:start", "1")?;
            match definition.kind() {
                NumberingKind::Bullet => {
                    Self::write_empty_value(&mut xml, "w:numFmt", "bullet")?;
                    Self::write_empty_value(&mut xml, "w:lvlText", "•")?;
                }
                NumberingKind::Decimal => {
                    Self::write_empty_value(&mut xml, "w:numFmt", "decimal")?;
                    Self::write_empty_value(&mut xml, "w:lvlText", "%1.")?;
                }
            }
            Self::write_empty_value(&mut xml, "w:lvlJc", "left")?;
            xml.write_event(Event::Start(BytesStart::new("w:pPr")))?;
            xml.write_event(Event::Start(BytesStart::new("w:tabs")))?;
            let mut tab = BytesStart::new("w:tab");
            tab.push_attribute(("w:val", "num"));
            tab.push_attribute(("w:pos", "720"));
            xml.write_event(Event::Empty(tab))?;
            xml.write_event(Event::End(BytesEnd::new("w:tabs")))?;
            let mut indentation = BytesStart::new("w:ind");
            indentation.push_attribute(("w:left", "720"));
            indentation.push_attribute(("w:hanging", "360"));
            xml.write_event(Event::Empty(indentation))?;
            xml.write_event(Event::End(BytesEnd::new("w:pPr")))?;
            xml.write_event(Event::End(BytesEnd::new("w:lvl")))?;
            xml.write_event(Event::End(BytesEnd::new("w:abstractNum")))?;
        }

        for instance in numbering.instances() {
            let number_id = instance.id().value().to_string();
            let mut number = BytesStart::new("w:num");
            number.push_attribute(("w:numId", number_id.as_str()));
            xml.write_event(Event::Start(number))?;
            let definition = instance.definition().value().to_string();
            Self::write_empty_value(&mut xml, "w:abstractNumId", definition.as_str())?;
            if let Some(start) = instance.start_override() {
                let mut level_override = BytesStart::new("w:lvlOverride");
                level_override.push_attribute(("w:ilvl", "0"));
                xml.write_event(Event::Start(level_override))?;
                let start = start.to_string();
                Self::write_empty_value(&mut xml, "w:startOverride", start.as_str())?;
                xml.write_event(Event::End(BytesEnd::new("w:lvlOverride")))?;
            }
            xml.write_event(Event::End(BytesEnd::new("w:num")))?;
        }

        xml.write_event(Event::End(BytesEnd::new("w:numbering")))?;
        Ok(())
    }
}
