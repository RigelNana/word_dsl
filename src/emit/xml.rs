use super::*;

impl<W: Write + Seek> Emitter<W> {
    pub(super) fn write_empty_value<T>(
        xml: &mut Writer<T>,
        name: &str,
        value: &str,
    ) -> io::Result<()>
    where
        T: Write,
    {
        let mut element = BytesStart::new(name);
        element.push_attribute(("w:val", value));
        xml.write_event(Event::Empty(element))
    }
    pub(super) fn write_declaration<T>(xml: &mut Writer<T>) -> io::Result<()>
    where
        T: Write,
    {
        xml.write_event(Event::Decl(BytesDecl::new(
            "1.0",
            Some("UTF-8"),
            Some("yes"),
        )))
    }
}
