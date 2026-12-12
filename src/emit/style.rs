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

        if let Some(languages) = styles.default_languages() {
            xml.write_event(Event::Start(BytesStart::new("w:docDefaults")))?;
            xml.write_event(Event::Start(BytesStart::new("w:rPrDefault")))?;
            xml.write_event(Event::Start(BytesStart::new("w:rPr")))?;
            let mut lang = BytesStart::new("w:lang");
            if let Some(latin) = languages.latin() {
                lang.push_attribute(("w:val", latin.as_str()));
            }
            if let Some(east_asia) = languages.east_asia() {
                lang.push_attribute(("w:eastAsia", east_asia.as_str()));
            }
            xml.write_event(Event::Empty(lang))?;
            xml.write_event(Event::End(BytesEnd::new("w:rPr")))?;
            xml.write_event(Event::End(BytesEnd::new("w:rPrDefault")))?;
            xml.write_event(Event::End(BytesEnd::new("w:docDefaults")))?;
        }

        let mut normal = BytesStart::new("w:style");
        normal.push_attribute(("w:type", "paragraph"));
        normal.push_attribute(("w:default", "1"));
        normal.push_attribute(("w:styleId", "Normal"));
        xml.write_event(Event::Start(normal))?;
        Self::write_empty_value(&mut xml, "w:name", "Normal")?;
        xml.write_event(Event::Empty(BytesStart::new("w:qFormat")))?;
        if let Some(properties) = styles.normal_style() {
            let format = properties.paragraph();
            if !format.is_empty() {
                xml.write_event(Event::Start(BytesStart::new("w:pPr")))?;
                if let Some(keep) = format.keeps_with_next() {
                    Self::write_on_off(&mut xml, "w:keepNext", keep)?;
                }
                if let Some(keep) = format.keeps_together() {
                    Self::write_on_off(&mut xml, "w:keepLines", keep)?;
                }
                if let Some(value) = format.page_break_before() {
                    Self::write_on_off(&mut xml, "w:pageBreakBefore", value)?;
                }
                if let Some(value) = format.widow_control() {
                    Self::write_on_off(&mut xml, "w:widowControl", value)?;
                }
                Self::write_paragraph_format_properties(&mut xml, format, format.outline_level())?;
                xml.write_event(Event::End(BytesEnd::new("w:pPr")))?;
            }
            Self::write_style_run_properties(
                &mut xml,
                properties.font(),
                properties.color(),
                None,
            )?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:style")))?;

        let mut default_character = BytesStart::new("w:style");
        default_character.push_attribute(("w:type", "character"));
        default_character.push_attribute(("w:default", "1"));
        default_character.push_attribute(("w:styleId", "DefaultParagraphFont"));
        xml.write_event(Event::Start(default_character))?;
        Self::write_empty_value(&mut xml, "w:name", "Default Paragraph Font")?;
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

                if let Some(properties) = styles.heading_style(index) {
                    let format = properties.paragraph();
                    xml.write_event(Event::Start(BytesStart::new("w:pPr")))?;
                    Self::write_on_off(
                        &mut xml,
                        "w:keepNext",
                        format.keeps_with_next().unwrap_or(true),
                    )?;
                    Self::write_on_off(
                        &mut xml,
                        "w:keepLines",
                        format.keeps_together().unwrap_or(true),
                    )?;
                    if let Some(value) = format.page_break_before() {
                        Self::write_on_off(&mut xml, "w:pageBreakBefore", value)?;
                    }
                    if let Some(value) = format.widow_control() {
                        Self::write_on_off(&mut xml, "w:widowControl", value)?;
                    }
                    if let Some(binding) = styles.heading_numbering()
                        && (index as u8) < binding.level_count()
                    {
                        let number_id = binding.number_id().value().to_string();
                        xml.write_event(Event::Start(BytesStart::new("w:numPr")))?;
                        Self::write_empty_value(&mut xml, "w:ilvl", outline_level.as_str())?;
                        Self::write_empty_value(&mut xml, "w:numId", number_id.as_str())?;
                        xml.write_event(Event::End(BytesEnd::new("w:numPr")))?;
                    }
                    let effective_outline = format
                        .outline_level()
                        .unwrap_or(WordOutlineLevel::from_validated(index as u8));
                    Self::write_paragraph_format_properties(
                        &mut xml,
                        format,
                        Some(effective_outline),
                    )?;
                    xml.write_event(Event::End(BytesEnd::new("w:pPr")))?;
                    Self::write_style_run_properties(
                        &mut xml,
                        properties.font(),
                        properties.color(),
                        None,
                    )?;
                } else {
                    xml.write_event(Event::Start(BytesStart::new("w:pPr")))?;
                    xml.write_event(Event::Empty(BytesStart::new("w:keepNext")))?;
                    xml.write_event(Event::Empty(BytesStart::new("w:keepLines")))?;
                    if let Some(binding) = styles.heading_numbering()
                        && (index as u8) < binding.level_count()
                    {
                        let number_id = binding.number_id().value().to_string();
                        xml.write_event(Event::Start(BytesStart::new("w:numPr")))?;
                        Self::write_empty_value(&mut xml, "w:ilvl", outline_level.as_str())?;
                        Self::write_empty_value(&mut xml, "w:numId", number_id.as_str())?;
                        xml.write_event(Event::End(BytesEnd::new("w:numPr")))?;
                    }
                    Self::write_empty_value(&mut xml, "w:outlineLvl", outline_level.as_str())?;
                    xml.write_event(Event::End(BytesEnd::new("w:pPr")))?;

                    xml.write_event(Event::Start(BytesStart::new("w:rPr")))?;
                    xml.write_event(Event::Empty(BytesStart::new("w:b")))?;
                    Self::write_empty_value(&mut xml, "w:sz", size.as_str())?;
                    Self::write_empty_value(&mut xml, "w:szCs", size.as_str())?;
                    xml.write_event(Event::End(BytesEnd::new("w:rPr")))?;
                }
                xml.write_event(Event::End(BytesEnd::new("w:style")))?;
            }
        }
        for index in 0..9 {
            let Some(properties) = styles.toc_style(index) else {
                continue;
            };
            let level = index + 1;
            let style_id = format!("TOC{level}");
            let style_name = format!("toc {level}");

            let mut style = BytesStart::new("w:style");
            style.push_attribute(("w:type", "paragraph"));
            style.push_attribute(("w:styleId", style_id.as_str()));
            xml.write_event(Event::Start(style))?;
            Self::write_empty_value(&mut xml, "w:name", style_name.as_str())?;
            Self::write_empty_value(&mut xml, "w:basedOn", "Normal")?;
            Self::write_empty_value(&mut xml, "w:next", "Normal")?;
            Self::write_empty_value(&mut xml, "w:uiPriority", "39")?;
            xml.write_event(Event::Empty(BytesStart::new("w:unhideWhenUsed")))?;
            xml.write_event(Event::Empty(BytesStart::new("w:qFormat")))?;

            let format = properties.paragraph();
            if !format.is_empty() {
                xml.write_event(Event::Start(BytesStart::new("w:pPr")))?;
                if let Some(keep) = format.keeps_with_next() {
                    Self::write_on_off(&mut xml, "w:keepNext", keep)?;
                }
                if let Some(keep) = format.keeps_together() {
                    Self::write_on_off(&mut xml, "w:keepLines", keep)?;
                }
                if let Some(value) = format.page_break_before() {
                    Self::write_on_off(&mut xml, "w:pageBreakBefore", value)?;
                }
                if let Some(value) = format.widow_control() {
                    Self::write_on_off(&mut xml, "w:widowControl", value)?;
                }
                Self::write_paragraph_format_properties(&mut xml, format, format.outline_level())?;
                xml.write_event(Event::End(BytesEnd::new("w:pPr")))?;
            }
            Self::write_style_run_properties(
                &mut xml,
                properties.font(),
                properties.color(),
                None,
            )?;
            xml.write_event(Event::End(BytesEnd::new("w:style")))?;
        }
        for style in styles.paragraph_styles() {
            Self::write_custom_paragraph_style(&mut xml, style)?;
        }
        for style in styles.character_styles() {
            Self::write_custom_character_style(&mut xml, style)?;
        }

        xml.write_event(Event::End(BytesEnd::new("w:styles")))?;
        Ok(())
    }
    pub(super) fn write_custom_character_style<T: Write>(
        xml: &mut Writer<T>,
        style: &WordCharacterStyle,
    ) -> io::Result<()> {
        let style_id = Self::custom_character_style_id(style.id().value());
        let mut element = BytesStart::new("w:style");
        element.push_attribute(("w:type", "character"));
        element.push_attribute(("w:customStyle", "1"));
        element.push_attribute(("w:styleId", style_id.as_str()));
        xml.write_event(Event::Start(element))?;
        Self::write_empty_value(xml, "w:name", style.name())?;
        Self::write_empty_value(xml, "w:basedOn", "DefaultParagraphFont")?;
        xml.write_event(Event::Empty(BytesStart::new("w:qFormat")))?;

        let properties = style.properties();
        Self::write_style_run_properties(xml, properties.font(), properties.color(), None)?;
        xml.write_event(Event::End(BytesEnd::new("w:style")))?;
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
        let format = properties.paragraph();
        if !format.is_empty() {
            xml.write_event(Event::Start(BytesStart::new("w:pPr")))?;
            if let Some(keep) = format.keeps_with_next() {
                Self::write_on_off(xml, "w:keepNext", keep)?;
            }
            if let Some(keep) = format.keeps_together() {
                Self::write_on_off(xml, "w:keepLines", keep)?;
            }
            if let Some(value) = format.page_break_before() {
                Self::write_on_off(xml, "w:pageBreakBefore", value)?;
            }
            if let Some(value) = format.widow_control() {
                Self::write_on_off(xml, "w:widowControl", value)?;
            }
            Self::write_paragraph_format_properties(xml, format, format.outline_level())?;
            xml.write_event(Event::End(BytesEnd::new("w:pPr")))?;
        }

        Self::write_style_run_properties(xml, properties.font(), properties.color(), None)?;
        xml.write_event(Event::End(BytesEnd::new("w:style")))?;
        Ok(())
    }
    pub(super) fn write_style_run_properties<T: Write>(
        xml: &mut Writer<T>,
        font: &WordStyleFont,
        color: Option<WordColorIntent>,
        character_style: Option<&str>,
    ) -> io::Result<()> {
        if font.family().is_some()
            || font.size().is_some()
            || font.bold().is_some()
            || font.italic().is_some()
            || font.underline().is_some()
            || font.baseline().is_some()
            || font.strikethrough().is_some()
            || font.emphasis_mark().is_some()
            || font.scale().is_some()
            || font.spacing().is_some()
            || font.position().is_some()
            || font.double_strikethrough().is_some()
            || font.all_caps().is_some()
            || font.small_caps().is_some()
            || font.outline().is_some()
            || font.shadow().is_some()
            || font.emboss().is_some()
            || font.imprint().is_some()
            || font.hidden().is_some()
            || font.kerning().is_some()
            || font.underline_color().is_some()
            || font.highlight().is_some()
            || font.fit_text().is_some()
            || color.is_some()
            || character_style.is_some()
        {
            xml.write_event(Event::Start(BytesStart::new("w:rPr")))?;
            if let Some(character_style) = character_style {
                Self::write_empty_value(xml, "w:rStyle", character_style)?;
            }
            if let Some(family) = font.family() {
                Self::write_font_family(xml, family)?;
            }
            if let Some(bold) = font.bold() {
                Self::write_on_off(xml, "w:b", bold)?;
            }
            if let Some(italic) = font.italic() {
                Self::write_on_off(xml, "w:i", italic)?;
            }
            if let Some(all_caps) = font.all_caps() {
                Self::write_on_off(xml, "w:caps", all_caps)?;
            }
            if let Some(small_caps) = font.small_caps() {
                Self::write_on_off(xml, "w:smallCaps", small_caps)?;
            }
            if let Some(strikethrough) = font.strikethrough() {
                Self::write_on_off(xml, "w:strike", strikethrough)?;
            }
            if let Some(double_strikethrough) = font.double_strikethrough() {
                Self::write_on_off(xml, "w:dstrike", double_strikethrough)?;
            }
            if let Some(outline) = font.outline() {
                Self::write_on_off(xml, "w:outline", outline)?;
            }
            if let Some(shadow) = font.shadow() {
                Self::write_on_off(xml, "w:shadow", shadow)?;
            }
            if let Some(emboss) = font.emboss() {
                Self::write_on_off(xml, "w:emboss", emboss)?;
            }
            if let Some(imprint) = font.imprint() {
                Self::write_on_off(xml, "w:imprint", imprint)?;
            }
            if let Some(hidden) = font.hidden() {
                Self::write_on_off(xml, "w:vanish", hidden)?;
            }
            if let Some(color) = color {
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
            if let Some(spacing) = font.spacing() {
                let value = spacing.twips().to_string();
                Self::write_empty_value(xml, "w:spacing", value.as_str())?;
            }
            if let Some(scale) = font.scale() {
                let value = scale.percent().to_string();
                Self::write_empty_value(xml, "w:w", value.as_str())?;
            }
            if let Some(kerning) = font.kerning() {
                let value = kerning.half_points().to_string();
                Self::write_empty_value(xml, "w:kern", value.as_str())?;
            }
            if let Some(position) = font.position() {
                let value = position.half_points().to_string();
                Self::write_empty_value(xml, "w:position", value.as_str())?;
            }
            if let Some(size) = font.size() {
                let value = size.half_points().to_string();
                Self::write_empty_value(xml, "w:sz", value.as_str())?;
                Self::write_empty_value(xml, "w:szCs", value.as_str())?;
            }
            if let Some(highlight) = font.highlight() {
                let value = match highlight {
                    WordHighlightColor::None => "none",
                    WordHighlightColor::Black => "black",
                    WordHighlightColor::Blue => "blue",
                    WordHighlightColor::Cyan => "cyan",
                    WordHighlightColor::Green => "green",
                    WordHighlightColor::Magenta => "magenta",
                    WordHighlightColor::Red => "red",
                    WordHighlightColor::Yellow => "yellow",
                    WordHighlightColor::White => "white",
                    WordHighlightColor::DarkBlue => "darkBlue",
                    WordHighlightColor::DarkCyan => "darkCyan",
                    WordHighlightColor::DarkGreen => "darkGreen",
                    WordHighlightColor::DarkMagenta => "darkMagenta",
                    WordHighlightColor::DarkRed => "darkRed",
                    WordHighlightColor::DarkYellow => "darkYellow",
                    WordHighlightColor::DarkGray => "darkGray",
                    WordHighlightColor::LightGray => "lightGray",
                };
                Self::write_empty_value(xml, "w:highlight", value)?;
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
                let mut element = BytesStart::new("w:u");
                element.push_attribute(("w:val", value));
                if let Some(underline_color) = font.underline_color() {
                    match underline_color {
                        WordUnderlineColor::Auto => {
                            element.push_attribute(("w:color", "auto"));
                        }
                        WordUnderlineColor::Rgb(value) => {
                            let value = format!("{:06X}", value.value());
                            element.push_attribute(("w:color", value.as_str()));
                        }
                    }
                }
                xml.write_event(Event::Empty(element))?;
            }
            if let Some(fit_text) = font.fit_text() {
                let width = fit_text.twips().to_string();
                let id = fit_text.id().map(|value| value.to_string());
                let mut element = BytesStart::new("w:fitText");
                element.push_attribute(("w:val", width.as_str()));
                if let Some(id) = id.as_deref() {
                    element.push_attribute(("w:id", id));
                }
                xml.write_event(Event::Empty(element))?;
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
        Ok(())
    }
    fn write_font_family<T: Write>(
        xml: &mut Writer<T>,
        family: &WordFontFamilyPlan,
    ) -> io::Result<()> {
        let mut fonts = BytesStart::new("w:rFonts");
        if let Some(intent) = family.ascii() {
            Self::push_font_slot(
                &mut fonts,
                "w:ascii",
                "w:asciiTheme",
                "majorHAnsi",
                "minorHAnsi",
                intent,
            );
        }
        if let Some(intent) = family.high_ansi() {
            Self::push_font_slot(
                &mut fonts,
                "w:hAnsi",
                "w:hAnsiTheme",
                "majorHAnsi",
                "minorHAnsi",
                intent,
            );
        }
        if let Some(intent) = family.east_asia() {
            Self::push_font_slot(
                &mut fonts,
                "w:eastAsia",
                "w:eastAsiaTheme",
                "majorEastAsia",
                "minorEastAsia",
                intent,
            );
        }
        if let Some(intent) = family.complex_script() {
            Self::push_font_slot(
                &mut fonts,
                "w:cs",
                "w:cstheme",
                "majorBidi",
                "minorBidi",
                intent,
            );
        }
        xml.write_event(Event::Empty(fonts))
    }
    fn push_font_slot(
        fonts: &mut BytesStart,
        literal_attr: &'static str,
        theme_attr: &'static str,
        major_theme: &'static str,
        minor_theme: &'static str,
        intent: &WordFontFamilyIntent,
    ) {
        match intent {
            WordFontFamilyIntent::Literal(name) => {
                fonts.push_attribute((literal_attr, name.as_str()));
            }
            WordFontFamilyIntent::ThemeMajor => {
                fonts.push_attribute((theme_attr, major_theme));
            }
            WordFontFamilyIntent::ThemeMinor => {
                fonts.push_attribute((theme_attr, minor_theme));
            }
        }
    }
    pub(super) fn custom_paragraph_style_id(value: u32) -> String {
        format!("DslParagraph{}", value + 1)
    }
    pub(super) fn custom_character_style_id(value: u32) -> String {
        format!("DslCharacter{}", value + 1)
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
