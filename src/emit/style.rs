use super::*;

impl<W: Write + Seek> Emitter<W> {
    pub(super) fn write_word_styles(
        archive: &mut ZipWriter<W>,
        styles: &WordStyles,
    ) -> Result<(), EmitError> {
        const HEADING_HALF_POINT_SIZES: [u8; 9] = [32, 26, 24, 22, 20, 18, 18, 18, 18];

        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;

        let mut root = BytesStart::new("w:styles");
        root.push_attribute(("xmlns:w", WORDPROCESSINGML_NAMESPACE));
        xml.write_event(Event::Start(root))?;

        let mut normal = BytesStart::new("w:style");
        normal.push_attribute(("w:type", "paragraph"));
        normal.push_attribute(("w:default", "1"));
        normal.push_attribute(("w:styleId", "Normal"));
        xml.write_event(Event::Start(normal))?;
        Self::write_empty_value(&mut xml, "w:name", "Normal")?;
        xml.write_event(Event::Empty(BytesStart::new("w:qFormat")))?;
        xml.write_event(Event::End(BytesEnd::new("w:style")))?;

        if styles.includes_headings() {
            for (index, size) in HEADING_HALF_POINT_SIZES.into_iter().enumerate() {
                let level = index + 1;
                let style_id = format!("Heading{level}");
                let style_name = format!("heading {level}");
                let outline_level = index.to_string();
                let size = size.to_string();

                let mut style = BytesStart::new("w:style");
                style.push_attribute(("w:type", "paragraph"));
                style.push_attribute(("w:styleId", style_id.as_str()));
                xml.write_event(Event::Start(style))?;
                Self::write_empty_value(&mut xml, "w:name", style_name.as_str())?;
                Self::write_empty_value(&mut xml, "w:basedOn", "Normal")?;
                Self::write_empty_value(&mut xml, "w:next", "Normal")?;
                xml.write_event(Event::Empty(BytesStart::new("w:qFormat")))?;

                xml.write_event(Event::Start(BytesStart::new("w:pPr")))?;
                xml.write_event(Event::Empty(BytesStart::new("w:keepNext")))?;
                xml.write_event(Event::Empty(BytesStart::new("w:keepLines")))?;
                Self::write_empty_value(&mut xml, "w:outlineLvl", outline_level.as_str())?;
                xml.write_event(Event::End(BytesEnd::new("w:pPr")))?;

                xml.write_event(Event::Start(BytesStart::new("w:rPr")))?;
                xml.write_event(Event::Empty(BytesStart::new("w:b")))?;
                Self::write_empty_value(&mut xml, "w:sz", size.as_str())?;
                Self::write_empty_value(&mut xml, "w:szCs", size.as_str())?;
                xml.write_event(Event::End(BytesEnd::new("w:rPr")))?;
                xml.write_event(Event::End(BytesEnd::new("w:style")))?;
            }
        }
        for style in styles.paragraph_styles() {
            Self::write_custom_paragraph_style(&mut xml, style)?;
        }

        xml.write_event(Event::End(BytesEnd::new("w:styles")))?;
        Ok(())
    }
    pub(super) fn write_custom_paragraph_style<T: Write>(
        xml: &mut Writer<T>,
        style: &WordParagraphStyle,
    ) -> io::Result<()> {
        let style_id = Self::custom_paragraph_style_id(style.id().value());
        let mut element = BytesStart::new("w:style");
        element.push_attribute(("w:type", "paragraph"));
        element.push_attribute(("w:customStyle", "1"));
        element.push_attribute(("w:styleId", style_id.as_str()));
        xml.write_event(Event::Start(element))?;
        Self::write_empty_value(xml, "w:name", style.name())?;
        Self::write_empty_value(xml, "w:basedOn", "Normal")?;
        Self::write_empty_value(xml, "w:next", "Normal")?;
        xml.write_event(Event::Empty(BytesStart::new("w:qFormat")))?;

        let properties = style.properties();
        if properties.alignment().is_some()
            || properties.spacing_before().is_some()
            || properties.spacing_after().is_some()
            || properties.keeps_with_next().is_some()
            || properties.keeps_together().is_some()
        {
            xml.write_event(Event::Start(BytesStart::new("w:pPr")))?;
            if let Some(keep) = properties.keeps_with_next() {
                Self::write_on_off(xml, "w:keepNext", keep)?;
            }
            if let Some(keep) = properties.keeps_together() {
                Self::write_on_off(xml, "w:keepLines", keep)?;
            }
            if properties.spacing_before().is_some() || properties.spacing_after().is_some() {
                let mut spacing = BytesStart::new("w:spacing");
                let before = properties
                    .spacing_before()
                    .map(|value| value.value().to_string());
                let after = properties
                    .spacing_after()
                    .map(|value| value.value().to_string());
                if let Some(value) = before.as_deref() {
                    spacing.push_attribute(("w:before", value));
                }
                if let Some(value) = after.as_deref() {
                    spacing.push_attribute(("w:after", value));
                }
                xml.write_event(Event::Empty(spacing))?;
            }
            if let Some(alignment) = properties.alignment() {
                let value = match alignment {
                    WordParagraphAlignment::Left => "left",
                    WordParagraphAlignment::Center => "center",
                    WordParagraphAlignment::Right => "right",
                    WordParagraphAlignment::Justified => "both",
                };
                Self::write_empty_value(xml, "w:jc", value)?;
            }
            xml.write_event(Event::End(BytesEnd::new("w:pPr")))?;
        }

        let font = properties.font();
        if font.family().is_some()
            || font.size().is_some()
            || font.bold().is_some()
            || font.italic().is_some()
            || font.underline().is_some()
            || font.baseline().is_some()
            || font.strikethrough().is_some()
            || font.emphasis_mark().is_some()
            || properties.color().is_some()
        {
            xml.write_event(Event::Start(BytesStart::new("w:rPr")))?;
            if let Some(family) = font.family() {
                let mut fonts = BytesStart::new("w:rFonts");
                match family {
                    WordFontFamilyIntent::Literal(name) => {
                        fonts.push_attribute(("w:ascii", name.as_str()));
                        fonts.push_attribute(("w:hAnsi", name.as_str()));
                        fonts.push_attribute(("w:eastAsia", name.as_str()));
                        fonts.push_attribute(("w:cs", name.as_str()));
                    }
                    WordFontFamilyIntent::ThemeMajor => {
                        fonts.push_attribute(("w:asciiTheme", "majorHAnsi"));
                        fonts.push_attribute(("w:hAnsiTheme", "majorHAnsi"));
                        fonts.push_attribute(("w:eastAsiaTheme", "majorEastAsia"));
                        fonts.push_attribute(("w:cstheme", "majorBidi"));
                    }
                    WordFontFamilyIntent::ThemeMinor => {
                        fonts.push_attribute(("w:asciiTheme", "minorHAnsi"));
                        fonts.push_attribute(("w:hAnsiTheme", "minorHAnsi"));
                        fonts.push_attribute(("w:eastAsiaTheme", "minorEastAsia"));
                        fonts.push_attribute(("w:cstheme", "minorBidi"));
                    }
                }
                xml.write_event(Event::Empty(fonts))?;
            }
            if let Some(bold) = font.bold() {
                Self::write_on_off(xml, "w:b", bold)?;
            }
            if let Some(italic) = font.italic() {
                Self::write_on_off(xml, "w:i", italic)?;
            }
            if let Some(strikethrough) = font.strikethrough() {
                Self::write_on_off(xml, "w:strike", strikethrough)?;
            }
            if let Some(color) = properties.color() {
                let mut element = BytesStart::new("w:color");
                match color {
                    WordColorIntent::Rgb(value) => {
                        let value = format!("{:06X}", value.value());
                        element.push_attribute(("w:val", value.as_str()));
                        xml.write_event(Event::Empty(element))?;
                    }
                    WordColorIntent::ThemePrimary => {
                        element.push_attribute(("w:val", "auto"));
                        element.push_attribute(("w:themeColor", "accent1"));
                        xml.write_event(Event::Empty(element))?;
                    }
                }
            }
            if let Some(size) = font.size() {
                let value = size.half_points().to_string();
                Self::write_empty_value(xml, "w:sz", value.as_str())?;
                Self::write_empty_value(xml, "w:szCs", value.as_str())?;
            }
            if let Some(underline) = font.underline() {
                let value = match underline {
                    WordUnderlineStyle::None => "none",
                    WordUnderlineStyle::Single => "single",
                    WordUnderlineStyle::Words => "words",
                    WordUnderlineStyle::Double => "double",
                    WordUnderlineStyle::Thick => "thick",
                    WordUnderlineStyle::Dotted => "dotted",
                    WordUnderlineStyle::DottedHeavy => "dottedHeavy",
                    WordUnderlineStyle::Dash => "dash",
                    WordUnderlineStyle::DashedHeavy => "dashedHeavy",
                    WordUnderlineStyle::DashLong => "dashLong",
                    WordUnderlineStyle::DashLongHeavy => "dashLongHeavy",
                    WordUnderlineStyle::DotDash => "dotDash",
                    WordUnderlineStyle::DashDotHeavy => "dashDotHeavy",
                    WordUnderlineStyle::DotDotDash => "dotDotDash",
                    WordUnderlineStyle::DashDotDotHeavy => "dashDotDotHeavy",
                    WordUnderlineStyle::Wave => "wave",
                    WordUnderlineStyle::WavyHeavy => "wavyHeavy",
                    WordUnderlineStyle::WavyDouble => "wavyDouble",
                };
                Self::write_empty_value(xml, "w:u", value)?;
            }
            if let Some(baseline) = font.baseline() {
                let value = match baseline {
                    WordBaselinePosition::Normal => "baseline",
                    WordBaselinePosition::Superscript => "superscript",
                    WordBaselinePosition::Subscript => "subscript",
                };
                Self::write_empty_value(xml, "w:vertAlign", value)?;
            }
            if let Some(emphasis_mark) = font.emphasis_mark() {
                let value = match emphasis_mark {
                    WordEmphasisMark::None => "none",
                    WordEmphasisMark::Dot => "dot",
                    WordEmphasisMark::Comma => "comma",
                    WordEmphasisMark::Circle => "circle",
                    WordEmphasisMark::UnderDot => "underDot",
                };
                Self::write_empty_value(xml, "w:em", value)?;
            }
            xml.write_event(Event::End(BytesEnd::new("w:rPr")))?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:style")))?;
        Ok(())
    }
    pub(super) fn custom_paragraph_style_id(value: u32) -> String {
        format!("DslParagraph{}", value + 1)
    }
    pub(super) fn write_on_off<T: Write>(
        xml: &mut Writer<T>,
        name: &str,
        enabled: bool,
    ) -> io::Result<()> {
        if enabled {
            xml.write_event(Event::Empty(BytesStart::new(name)))
        } else {
            Self::write_empty_value(xml, name, "0")
        }
    }
}
