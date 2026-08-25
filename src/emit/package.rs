use super::*;

impl<W: Write + Seek> Emitter<W> {
    pub(super) fn start_entry(archive: &mut ZipWriter<W>, name: &str) -> Result<(), EmitError> {
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(6))
            .last_modified_time(DateTime::default())
            .unix_permissions(0o644);
        archive.start_file(name, options)?;
        Ok(())
    }
    pub(super) fn write_content_types(
        archive: &mut ZipWriter<W>,
        package: &PackagePlan,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;

        let mut types = BytesStart::new("Types");
        types.push_attribute(("xmlns", CONTENT_TYPES_NAMESPACE));
        xml.write_event(Event::Start(types))?;

        let mut relationships = BytesStart::new("Default");
        relationships.push_attribute(("Extension", "rels"));
        relationships.push_attribute(("ContentType", RELATIONSHIPS_CONTENT_TYPE));
        xml.write_event(Event::Empty(relationships))?;

        for part in package.parts() {
            let mut content_type = BytesStart::new("Override");
            content_type.push_attribute(("PartName", part.name().as_str()));
            content_type.push_attribute(("ContentType", part.content_type().as_str()));
            xml.write_event(Event::Empty(content_type))?;
        }

        xml.write_event(Event::End(BytesEnd::new("Types")))?;
        Ok(())
    }
    pub(super) fn write_package_relationships(
        archive: &mut ZipWriter<W>,
        package: &PackagePlan,
    ) -> Result<(), EmitError> {
        Self::write_relationships(archive, package, RelationshipSource::PackageRoot)
    }
    pub(super) fn write_relationships(
        archive: &mut ZipWriter<W>,
        package: &PackagePlan,
        source: RelationshipSource,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;

        let mut relationships = BytesStart::new("Relationships");
        relationships.push_attribute(("xmlns", RELATIONSHIPS_NAMESPACE));
        xml.write_event(Event::Start(relationships))?;

        for (index, relationship) in package.relationships_from(source).enumerate() {
            let RelationshipTarget::Internal(target) = relationship.target();
            let target = match source {
                RelationshipSource::PackageRoot => {
                    package.part(target).name().zip_name().to_owned()
                }
                RelationshipSource::Part(source) => package
                    .part(target)
                    .name()
                    .relative_target_from(package.part(source).name()),
            };
            let id = format!("rId{}", index + 1);
            let mut element = BytesStart::new("Relationship");
            element.push_attribute(("Id", id.as_str()));
            element.push_attribute(("Type", relationship.kind().type_uri()));
            element.push_attribute(("Target", target.as_str()));
            xml.write_event(Event::Empty(element))?;
        }

        xml.write_event(Event::End(BytesEnd::new("Relationships")))?;
        Ok(())
    }
    pub(super) fn write_part(
        archive: &mut ZipWriter<W>,
        package: &PackagePlan,
        part: &Part,
    ) -> Result<(), EmitError> {
        match (part.kind(), part.body()) {
            (PartKind::MainDocument, PartBody::MainDocument(document)) => {
                Self::write_word_document(archive, package, document)
            }
            (PartKind::Styles, PartBody::Styles(styles)) => {
                Self::write_word_styles(archive, styles)
            }
            (PartKind::Theme, PartBody::Theme(theme)) => Self::write_word_theme(archive, theme),
            (PartKind::Numbering, PartBody::Numbering(numbering)) => {
                Self::write_word_numbering(archive, numbering)
            }
            (PartKind::Settings, PartBody::Settings(settings)) => {
                Self::write_word_settings(archive, *settings)
            }
            (PartKind::CoreProperties, PartBody::CoreProperties(core_properties)) => {
                Self::write_core_properties(archive, core_properties)
            }
            (PartKind::Image, PartBody::Image(image)) => {
                archive.write_all(image.bytes())?;
                Ok(())
            }
            _ => unreachable!("validated part kind and body must agree"),
        }
    }
    pub(super) fn write_core_properties(
        archive: &mut ZipWriter<W>,
        properties: &CoreProperties,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;

        let mut root = BytesStart::new("cp:coreProperties");
        root.push_attribute(("xmlns:cp", CORE_PROPERTIES_NAMESPACE));
        root.push_attribute(("xmlns:dc", DUBLIN_CORE_ELEMENTS_NAMESPACE));
        xml.write_event(Event::Start(root))?;

        if let Some(title) = properties.title() {
            Self::write_core_property_text(&mut xml, "dc:title", title)?;
        }
        if !properties.authors().is_empty() {
            xml.write_event(Event::Start(BytesStart::new("dc:creator")))?;
            for (index, author) in properties.authors().iter().enumerate() {
                if index > 0 {
                    xml.write_event(Event::Text(BytesText::new("; ")))?;
                }
                xml.write_event(Event::Text(BytesText::new(author.as_str())))?;
            }
            xml.write_event(Event::End(BytesEnd::new("dc:creator")))?;
        }
        if let Some(language) = properties.language() {
            Self::write_core_property_text(&mut xml, "dc:language", language.as_text())?;
        }

        xml.write_event(Event::End(BytesEnd::new("cp:coreProperties")))?;
        Ok(())
    }
    pub(super) fn write_core_property_text<T>(
        xml: &mut Writer<T>,
        name: &str,
        value: &Text,
    ) -> io::Result<()>
    where
        T: Write,
    {
        xml.write_event(Event::Start(BytesStart::new(name)))?;
        xml.write_event(Event::Text(BytesText::new(value.as_str())))?;
        xml.write_event(Event::End(BytesEnd::new(name)))
    }
}
