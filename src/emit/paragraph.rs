use super::*;

impl<W: Write + Seek> Emitter<W> {
    pub(super) fn write_paragraph<T: Write>(
        xml: &mut Writer<T>,
        paragraph: &Paragraph,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:p")))?;
        let properties = paragraph.properties();
        let direct = properties.direct();
        if properties.style().is_some()
            || properties.outline_level().is_some()
            || properties.numbering().is_some()
            || !direct.is_empty()
            || properties.section().is_some()
        {
            xml.write_event(Event::Start(BytesStart::new("w:pPr")))?;
            if let Some(style) = properties.style() {
                let style_id = match style {
                    ParagraphStyleReference::Builtin(BuiltinParagraphStyle::Heading(level)) => {
                        format!("Heading{level}")
                    }
                    ParagraphStyleReference::Custom(id) => {
                        Self::custom_paragraph_style_id(id.value())
                    }
                };
                Self::write_empty_value(xml, "w:pStyle", style_id.as_str())?;
            }
            if let Some(value) = direct.keeps_with_next() {
                Self::write_on_off(xml, "w:keepNext", value)?;
            }
            if let Some(value) = direct.keeps_together() {
                Self::write_on_off(xml, "w:keepLines", value)?;
            }
            if let Some(value) = direct.page_break_before() {
                Self::write_on_off(xml, "w:pageBreakBefore", value)?;
            }
            if let Some(value) = direct.widow_control() {
                Self::write_on_off(xml, "w:widowControl", value)?;
            }
            if let Some(numbering) = properties.numbering() {
                xml.write_event(Event::Start(BytesStart::new("w:numPr")))?;
                let level = numbering.level().value().to_string();
                Self::write_empty_value(xml, "w:ilvl", level.as_str())?;
                let number_id = numbering.number_id().value().to_string();
                Self::write_empty_value(xml, "w:numId", number_id.as_str())?;
                xml.write_event(Event::End(BytesEnd::new("w:numPr")))?;
            }
            Self::write_paragraph_tabs(xml, direct.tabs())?;
            Self::write_paragraph_spacing(xml, direct.spacing())?;
            Self::write_paragraph_indentation(xml, direct.indentation())?;
            if let Some(alignment) = direct.alignment() {
                let value = match alignment {
                    WordParagraphAlignment::Left => "left",
                    WordParagraphAlignment::Center => "center",
                    WordParagraphAlignment::Right => "right",
                    WordParagraphAlignment::Justified => "both",
                };
                Self::write_empty_value(xml, "w:jc", value)?;
            }
            if let Some(level) = properties.outline_level() {
                let level = level.value().to_string();
                Self::write_empty_value(xml, "w:outlineLvl", level.as_str())?;
            }
            if let Some(section) = properties.section() {
                Self::write_section_properties(xml, section)?;
            }
            xml.write_event(Event::End(BytesEnd::new("w:pPr")))?;
        }
        for run in paragraph.runs() {
            Self::write_run(xml, run)?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:p")))?;
        Ok(())
    }

    fn write_paragraph_tabs<T: Write>(
        xml: &mut Writer<T>,
        tabs: &[crate::lir::WordTabStop],
    ) -> io::Result<()> {
        if tabs.is_empty() {
            return Ok(());
        }
        xml.write_event(Event::Start(BytesStart::new("w:tabs")))?;
        for tab in tabs {
            let alignment = match tab.alignment() {
                WordTabAlignment::Start => "start",
                WordTabAlignment::Center => "center",
                WordTabAlignment::End => "end",
                WordTabAlignment::Decimal => "decimal",
                WordTabAlignment::Bar => "bar",
                WordTabAlignment::Clear => "clear",
            };
            let position = tab.position().value().to_string();
            let mut element = BytesStart::new("w:tab");
            element.push_attribute(("w:val", alignment));
            let leader = match tab.leader() {
                WordTabLeader::None => None,
                WordTabLeader::Dot => Some("dot"),
                WordTabLeader::Hyphen => Some("hyphen"),
                WordTabLeader::Underscore => Some("underscore"),
                WordTabLeader::Heavy => Some("heavy"),
                WordTabLeader::MiddleDot => Some("middleDot"),
            };
            if let Some(leader) = leader {
                element.push_attribute(("w:leader", leader));
            }
            element.push_attribute(("w:pos", position.as_str()));
            xml.write_event(Event::Empty(element))?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:tabs")))
    }

    fn write_paragraph_spacing<T: Write>(
        xml: &mut Writer<T>,
        spacing: crate::lir::WordParagraphSpacing,
    ) -> io::Result<()> {
        if spacing.before().is_none() && spacing.after().is_none() && spacing.line().is_none() {
            return Ok(());
        }
        let before = spacing.before().map(|value| value.value().to_string());
        let after = spacing.after().map(|value| value.value().to_string());
        let line = spacing.line().map(|value| value.value().to_string());
        let mut element = BytesStart::new("w:spacing");
        if let Some(value) = before.as_deref() {
            element.push_attribute(("w:before", value));
        }
        if let Some(value) = after.as_deref() {
            element.push_attribute(("w:after", value));
        }
        if let Some(value) = line.as_deref() {
            element.push_attribute(("w:line", value));
        }
        if let Some(line) = spacing.line() {
            let rule = match line {
                WordLineSpacing::Multiple(_) => "auto",
                WordLineSpacing::Exact(_) => "exact",
                WordLineSpacing::AtLeast(_) => "atLeast",
            };
            element.push_attribute(("w:lineRule", rule));
        }
        xml.write_event(Event::Empty(element))
    }

    fn write_paragraph_indentation<T: Write>(
        xml: &mut Writer<T>,
        indentation: crate::lir::WordParagraphIndentation,
    ) -> io::Result<()> {
        if indentation.start().is_none()
            && indentation.end().is_none()
            && indentation.first_line().is_none()
            && indentation.hanging().is_none()
        {
            return Ok(());
        }
        let start = indentation.start().map(|value| value.value().to_string());
        let end = indentation.end().map(|value| value.value().to_string());
        let first_line = indentation
            .first_line()
            .map(|value| value.value().to_string());
        let hanging = indentation.hanging().map(|value| value.value().to_string());
        let mut element = BytesStart::new("w:ind");
        if let Some(value) = start.as_deref() {
            element.push_attribute(("w:start", value));
        }
        if let Some(value) = end.as_deref() {
            element.push_attribute(("w:end", value));
        }
        if let Some(value) = hanging.as_deref() {
            element.push_attribute(("w:hanging", value));
        }
        if let Some(value) = first_line.as_deref() {
            element.push_attribute(("w:firstLine", value));
        }
        xml.write_event(Event::Empty(element))
    }
}
