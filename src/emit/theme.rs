use super::*;

impl<W: Write + Seek> Emitter<W> {
    pub(super) fn write_word_theme(
        archive: &mut ZipWriter<W>,
        theme: &WordTheme,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;
        let mut root = BytesStart::new("a:theme");
        root.push_attribute(("xmlns:a", DRAWINGML_NAMESPACE));
        root.push_attribute(("name", "Word DSL Theme"));
        xml.write_event(Event::Start(root))?;
        xml.write_event(Event::Start(BytesStart::new("a:themeElements")))?;

        let mut colors = BytesStart::new("a:clrScheme");
        colors.push_attribute(("name", "Word DSL"));
        xml.write_event(Event::Start(colors))?;
        Self::write_theme_color(&mut xml, "a:dk1", theme.text_color())?;
        Self::write_theme_color(
            &mut xml,
            "a:lt1",
            crate::lir::RgbColor::from_validated(0xffffff),
        )?;
        Self::write_theme_color(
            &mut xml,
            "a:dk2",
            crate::lir::RgbColor::from_validated(0x44546a),
        )?;
        Self::write_theme_color(
            &mut xml,
            "a:lt2",
            crate::lir::RgbColor::from_validated(0xe7e6e6),
        )?;
        Self::write_theme_color(&mut xml, "a:accent1", theme.primary_color())?;
        Self::write_theme_color(
            &mut xml,
            "a:accent2",
            crate::lir::RgbColor::from_validated(0xed7d31),
        )?;
        Self::write_theme_color(
            &mut xml,
            "a:accent3",
            crate::lir::RgbColor::from_validated(0xa5a5a5),
        )?;
        Self::write_theme_color(
            &mut xml,
            "a:accent4",
            crate::lir::RgbColor::from_validated(0xffc000),
        )?;
        Self::write_theme_color(
            &mut xml,
            "a:accent5",
            crate::lir::RgbColor::from_validated(0x5b9bd5),
        )?;
        Self::write_theme_color(
            &mut xml,
            "a:accent6",
            crate::lir::RgbColor::from_validated(0x70ad47),
        )?;
        Self::write_theme_color(
            &mut xml,
            "a:hlink",
            crate::lir::RgbColor::from_validated(0x0563c1),
        )?;
        Self::write_theme_color(
            &mut xml,
            "a:folHlink",
            crate::lir::RgbColor::from_validated(0x954f72),
        )?;
        xml.write_event(Event::End(BytesEnd::new("a:clrScheme")))?;

        let mut fonts = BytesStart::new("a:fontScheme");
        fonts.push_attribute(("name", "Word DSL"));
        xml.write_event(Event::Start(fonts))?;
        Self::write_theme_font(&mut xml, "a:majorFont", theme.major_font())?;
        Self::write_theme_font(&mut xml, "a:minorFont", theme.minor_font())?;
        xml.write_event(Event::End(BytesEnd::new("a:fontScheme")))?;

        let mut format = BytesStart::new("a:fmtScheme");
        format.push_attribute(("name", "Word DSL"));
        xml.write_event(Event::Start(format))?;
        Self::write_theme_format_matrix(&mut xml)?;
        xml.write_event(Event::End(BytesEnd::new("a:fmtScheme")))?;
        xml.write_event(Event::End(BytesEnd::new("a:themeElements")))?;
        xml.write_event(Event::End(BytesEnd::new("a:theme")))?;
        Ok(())
    }
    pub(super) fn write_theme_color<T: Write>(
        xml: &mut Writer<T>,
        name: &str,
        color: crate::lir::RgbColor,
    ) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new(name)))?;
        let value = format!("{:06X}", color.value());
        let mut color = BytesStart::new("a:srgbClr");
        color.push_attribute(("val", value.as_str()));
        xml.write_event(Event::Empty(color))?;
        xml.write_event(Event::End(BytesEnd::new(name)))
    }
    pub(super) fn write_theme_font<T: Write>(
        xml: &mut Writer<T>,
        name: &str,
        family: &Text,
    ) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new(name)))?;
        for element_name in ["a:latin", "a:ea", "a:cs"] {
            let mut element = BytesStart::new(element_name);
            element.push_attribute(("typeface", family.as_str()));
            xml.write_event(Event::Empty(element))?;
        }
        xml.write_event(Event::End(BytesEnd::new(name)))
    }
    pub(super) fn write_theme_format_matrix<T: Write>(xml: &mut Writer<T>) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new("a:fillStyleLst")))?;
        for _ in 0..3 {
            Self::write_theme_placeholder_fill(xml)?;
        }
        xml.write_event(Event::End(BytesEnd::new("a:fillStyleLst")))?;

        xml.write_event(Event::Start(BytesStart::new("a:lnStyleLst")))?;
        for width in ["6350", "12700", "19050"] {
            let mut line = BytesStart::new("a:ln");
            line.push_attribute(("w", width));
            line.push_attribute(("cap", "flat"));
            line.push_attribute(("cmpd", "sng"));
            line.push_attribute(("algn", "ctr"));
            xml.write_event(Event::Start(line))?;
            Self::write_theme_placeholder_fill(xml)?;
            let mut dash = BytesStart::new("a:prstDash");
            dash.push_attribute(("val", "solid"));
            xml.write_event(Event::Empty(dash))?;
            let mut join = BytesStart::new("a:miter");
            join.push_attribute(("lim", "800000"));
            xml.write_event(Event::Empty(join))?;
            xml.write_event(Event::End(BytesEnd::new("a:ln")))?;
        }
        xml.write_event(Event::End(BytesEnd::new("a:lnStyleLst")))?;

        xml.write_event(Event::Start(BytesStart::new("a:effectStyleLst")))?;
        for _ in 0..3 {
            xml.write_event(Event::Start(BytesStart::new("a:effectStyle")))?;
            xml.write_event(Event::Empty(BytesStart::new("a:effectLst")))?;
            xml.write_event(Event::End(BytesEnd::new("a:effectStyle")))?;
        }
        xml.write_event(Event::End(BytesEnd::new("a:effectStyleLst")))?;

        xml.write_event(Event::Start(BytesStart::new("a:bgFillStyleLst")))?;
        for _ in 0..3 {
            Self::write_theme_placeholder_fill(xml)?;
        }
        xml.write_event(Event::End(BytesEnd::new("a:bgFillStyleLst")))
    }
    pub(super) fn write_theme_placeholder_fill<T: Write>(xml: &mut Writer<T>) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new("a:solidFill")))?;
        let mut color = BytesStart::new("a:schemeClr");
        color.push_attribute(("val", "phClr"));
        xml.write_event(Event::Empty(color))?;
        xml.write_event(Event::End(BytesEnd::new("a:solidFill")))
    }
}
