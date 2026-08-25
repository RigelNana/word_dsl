use std::error::Error;
use std::fmt;
use std::io::{self, Seek, Write};

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

use crate::lir::{
    BuiltinParagraphStyle, CoreProperties, DocumentBlock, FieldRepresentation, InlineImage,
    NumberingKind, PackagePlan, Paragraph, ParagraphStyleReference, Part, PartBody, PartId,
    PartKind, RelationshipSource, RelationshipTarget, Run, SectionBreakKind, SectionProperties,
    Table, TableRow, Text, WordBaselinePosition, WordColorIntent, WordDocument, WordEmphasisMark,
    WordField, WordFontFamilyIntent, WordNumbering, WordParagraphAlignment, WordParagraphStyle,
    WordSettings, WordStyles, WordTheme, WordUnderlineStyle,
};

const CONTENT_TYPES_ENTRY: &str = "[Content_Types].xml";
const PACKAGE_RELATIONSHIPS_ENTRY: &str = "_rels/.rels";
const CONTENT_TYPES_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/package/2006/content-types";
const RELATIONSHIPS_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships";
const CORE_PROPERTIES_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";
const DUBLIN_CORE_ELEMENTS_NAMESPACE: &str = "http://purl.org/dc/elements/1.1/";
const WORDPROCESSINGML_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const OFFICE_DOCUMENT_RELATIONSHIPS_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const WORDPROCESSING_DRAWING_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const DRAWINGML_NAMESPACE: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const DRAWINGML_PICTURE_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/drawingml/2006/picture";
const DRAWINGML_PICTURE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
const RELATIONSHIPS_CONTENT_TYPE: &str = "application/vnd.openxmlformats-package.relationships+xml";

/// Streams a validated package plan into a deterministic DOCX archive.
#[derive(Debug)]
pub struct Emitter<W> {
    output: W,
}

impl<W> Emitter<W> {
    /// Creates an emitter that owns its destination.
    pub const fn new(output: W) -> Self {
        Self { output }
    }
}

impl<W> Emitter<W>
where
    W: Write + Seek,
{
    /// Writes the package and returns the destination together with its manifest.
    ///
    /// Entry order, timestamps, compression settings, relationship IDs, namespace prefixes, and
    /// attribute order are fixed. Equal plans therefore produce equal bytes with the same crate
    /// versions and target.
    ///
    /// # Errors
    ///
    /// Returns [`EmitError`] when the destination or ZIP writer rejects a write. The destination
    /// may contain a partial archive after an error and must not be treated as a DOCX.
    pub fn emit(self, package: &PackagePlan) -> Result<EmitOutcome<W>, EmitError> {
        let mut archive = ZipWriter::new(self.output);
        let relationship_part_count = package
            .parts()
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                package
                    .relationships_from(RelationshipSource::Part(PartId::from_index(*index as u32)))
                    .next()
                    .is_some()
            })
            .count();
        let mut manifest = EmitManifest::new(package.parts().len() + relationship_part_count + 2);

        Self::start_entry(&mut archive, CONTENT_TYPES_ENTRY)?;
        Self::write_content_types(&mut archive, package)?;
        manifest.push(CONTENT_TYPES_ENTRY);

        Self::start_entry(&mut archive, PACKAGE_RELATIONSHIPS_ENTRY)?;
        Self::write_package_relationships(&mut archive, package)?;
        manifest.push(PACKAGE_RELATIONSHIPS_ENTRY);

        for (index, part) in package.parts().iter().enumerate() {
            Self::start_entry(&mut archive, part.name().zip_name())?;
            Self::write_part(&mut archive, package, part)?;
            manifest.push(part.name().zip_name());

            let source = RelationshipSource::Part(PartId::from_index(index as u32));
            if package.relationships_from(source).next().is_some() {
                let entry = part.name().relationships_zip_name();
                Self::start_entry(&mut archive, &entry)?;
                Self::write_relationships(&mut archive, package, source)?;
                manifest.push(&entry);
            }
        }

        let output = archive.finish()?;
        Ok(EmitOutcome { output, manifest })
    }

    fn start_entry(archive: &mut ZipWriter<W>, name: &str) -> Result<(), EmitError> {
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(6))
            .last_modified_time(DateTime::default())
            .unix_permissions(0o644);
        archive.start_file(name, options)?;
        Ok(())
    }

    fn write_content_types(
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

    fn write_package_relationships(
        archive: &mut ZipWriter<W>,
        package: &PackagePlan,
    ) -> Result<(), EmitError> {
        Self::write_relationships(archive, package, RelationshipSource::PackageRoot)
    }

    fn write_relationships(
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

    fn write_part(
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

    fn write_core_properties(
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

    fn write_core_property_text<T>(xml: &mut Writer<T>, name: &str, value: &Text) -> io::Result<()>
    where
        T: Write,
    {
        xml.write_event(Event::Start(BytesStart::new(name)))?;
        xml.write_event(Event::Text(BytesText::new(value.as_str())))?;
        xml.write_event(Event::End(BytesEnd::new(name)))
    }

    fn write_word_document(
        archive: &mut ZipWriter<W>,
        package: &PackagePlan,
        document: &WordDocument,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;

        let mut root = BytesStart::new("w:document");
        root.push_attribute(("xmlns:w", WORDPROCESSINGML_NAMESPACE));
        if document
            .blocks()
            .iter()
            .any(|block| matches!(block, DocumentBlock::InlineImage(_)))
        {
            root.push_attribute(("xmlns:r", OFFICE_DOCUMENT_RELATIONSHIPS_NAMESPACE));
            root.push_attribute(("xmlns:wp", WORDPROCESSING_DRAWING_NAMESPACE));
            root.push_attribute(("xmlns:a", DRAWINGML_NAMESPACE));
            root.push_attribute(("xmlns:pic", DRAWINGML_PICTURE_NAMESPACE));
        }
        root.push_attribute(("w:conformance", "transitional"));
        xml.write_event(Event::Start(root))?;
        xml.write_event(Event::Start(BytesStart::new("w:body")))?;

        for block in document.blocks() {
            match block {
                DocumentBlock::Paragraph(paragraph) => {
                    Self::write_paragraph(&mut xml, paragraph)?;
                }
                DocumentBlock::Table(table) => Self::write_table(&mut xml, table)?,
                DocumentBlock::InlineImage(image) => {
                    Self::write_inline_image(&mut xml, package, image)?;
                }
            }
        }
        if let Some(section) = document.final_section() {
            Self::write_section_properties(&mut xml, section)?;
        }

        xml.write_event(Event::End(BytesEnd::new("w:body")))?;
        xml.write_event(Event::End(BytesEnd::new("w:document")))?;
        Ok(())
    }

    fn write_paragraph<T: Write>(
        xml: &mut Writer<T>,
        paragraph: &Paragraph,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:p")))?;
        let properties = paragraph.properties();
        if properties.style().is_some()
            || properties.outline_level().is_some()
            || properties.numbering().is_some()
            || properties.keeps_with_next()
            || properties.keeps_together()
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
            if properties.keeps_with_next() {
                xml.write_event(Event::Empty(BytesStart::new("w:keepNext")))?;
            }
            if properties.keeps_together() {
                xml.write_event(Event::Empty(BytesStart::new("w:keepLines")))?;
            }
            if let Some(numbering) = properties.numbering() {
                xml.write_event(Event::Start(BytesStart::new("w:numPr")))?;
                let level = numbering.level().value().to_string();
                Self::write_empty_value(xml, "w:ilvl", level.as_str())?;
                let number_id = numbering.number_id().value().to_string();
                Self::write_empty_value(xml, "w:numId", number_id.as_str())?;
                xml.write_event(Event::End(BytesEnd::new("w:numPr")))?;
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
    fn write_section_properties<T: Write>(
        xml: &mut Writer<T>,
        properties: SectionProperties,
    ) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new("w:sectPr")))?;
        if let Some(SectionBreakKind::NextPage) = properties.break_kind() {
            Self::write_empty_value(xml, "w:type", "nextPage")?;
        }
        if let Some(page) = properties.page() {
            let size = page.size();
            let width = size.width().value().to_string();
            let height = size.height().value().to_string();
            let mut element = BytesStart::new("w:pgSz");
            element.push_attribute(("w:w", width.as_str()));
            element.push_attribute(("w:h", height.as_str()));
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
        }
        if let Some(columns) = properties.columns() {
            let count = columns.count().to_string();
            let mut element = BytesStart::new("w:cols");
            element.push_attribute(("w:num", count.as_str()));
            xml.write_event(Event::Empty(element))?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:sectPr")))
    }

    fn write_run<T: Write>(xml: &mut Writer<T>, run: &Run) -> Result<(), EmitError> {
        if let Some(field) = run.field() {
            return Self::write_field(xml, field, run);
        }
        Self::write_text_run(xml, run)
    }

    fn write_text_run<T: Write>(xml: &mut Writer<T>, run: &Run) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:r")))?;
        Self::write_run_properties(xml, run)?;
        let mut text = BytesStart::new("w:t");
        if run.text().preserves_space() {
            text.push_attribute(("xml:space", "preserve"));
        }
        xml.write_event(Event::Start(text))?;
        xml.write_event(Event::Text(BytesText::new(run.text().as_str())))?;
        xml.write_event(Event::End(BytesEnd::new("w:t")))?;
        xml.write_event(Event::End(BytesEnd::new("w:r")))?;
        Ok(())
    }

    fn write_run_properties<T: Write>(xml: &mut Writer<T>, run: &Run) -> Result<(), EmitError> {
        if run.is_bold()
            || run.is_italic()
            || run.is_underlined()
            || run.is_superscript()
            || run.is_subscript()
            || run.is_strikethrough()
        {
            xml.write_event(Event::Start(BytesStart::new("w:rPr")))?;
            if run.is_bold() {
                xml.write_event(Event::Empty(BytesStart::new("w:b")))?;
            }
            if run.is_italic() {
                xml.write_event(Event::Empty(BytesStart::new("w:i")))?;
            }
            if run.is_strikethrough() {
                xml.write_event(Event::Empty(BytesStart::new("w:strike")))?;
            }
            if run.is_underlined() {
                Self::write_empty_value(xml, "w:u", "single")?;
            }
            if run.is_superscript() {
                Self::write_empty_value(xml, "w:vertAlign", "superscript")?;
            } else if run.is_subscript() {
                Self::write_empty_value(xml, "w:vertAlign", "subscript")?;
            }
            xml.write_event(Event::End(BytesEnd::new("w:rPr")))?;
        }
        Ok(())
    }

    fn write_field<T: Write>(
        xml: &mut Writer<T>,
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
                        Self::write_run(xml, run)?;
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
                        Self::write_run(xml, run)?;
                    }
                }
                Self::write_field_character_run(xml, "end", field, formatting)?;
            }
        }
        Ok(())
    }

    fn write_field_character_run<T: Write>(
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

    fn write_word_settings(
        archive: &mut ZipWriter<W>,
        settings: WordSettings,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;
        let mut root = BytesStart::new("w:settings");
        root.push_attribute(("xmlns:w", WORDPROCESSINGML_NAMESPACE));
        xml.write_event(Event::Start(root))?;
        if settings.updates_fields_on_open() {
            Self::write_empty_value(&mut xml, "w:updateFields", "true")?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:settings")))?;
        Ok(())
    }

    fn write_inline_image<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        image: &InlineImage,
    ) -> Result<(), EmitError> {
        let width = image.extent().width().value().to_string();
        let height = image.extent().height().value().to_string();
        let document_property_id = image.document_property_id().to_string();
        let relationship_id = format!("rId{}", package.image_relationship_id(image.image()));
        let picture_name = format!("Picture {}", image.document_property_id());

        xml.write_event(Event::Start(BytesStart::new("w:p")))?;
        xml.write_event(Event::Start(BytesStart::new("w:r")))?;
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
        xml.write_event(Event::End(BytesEnd::new("w:r")))?;
        xml.write_event(Event::End(BytesEnd::new("w:p")))?;
        Ok(())
    }

    fn write_table<T: Write>(xml: &mut Writer<T>, table: &Table) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:tbl")))?;

        xml.write_event(Event::Start(BytesStart::new("w:tblPr")))?;
        let width = table.width().value().to_string();
        let mut table_width = BytesStart::new("w:tblW");
        table_width.push_attribute(("w:w", width.as_str()));
        table_width.push_attribute(("w:type", "dxa"));
        xml.write_event(Event::Empty(table_width))?;
        let mut layout = BytesStart::new("w:tblLayout");
        layout.push_attribute(("w:type", "fixed"));
        xml.write_event(Event::Empty(layout))?;
        xml.write_event(Event::End(BytesEnd::new("w:tblPr")))?;

        xml.write_event(Event::Start(BytesStart::new("w:tblGrid")))?;
        for column in table.grid().columns() {
            let width = column.value().to_string();
            let mut grid_column = BytesStart::new("w:gridCol");
            grid_column.push_attribute(("w:w", width.as_str()));
            xml.write_event(Event::Empty(grid_column))?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:tblGrid")))?;

        if let Some(header) = table.header() {
            Self::write_table_row(xml, header, true)?;
        }
        for row in table.rows() {
            Self::write_table_row(xml, row, false)?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:tbl")))?;
        Ok(())
    }

    fn write_table_row<T: Write>(
        xml: &mut Writer<T>,
        row: &TableRow,
        is_header: bool,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:tr")))?;
        if is_header {
            xml.write_event(Event::Start(BytesStart::new("w:trPr")))?;
            xml.write_event(Event::Empty(BytesStart::new("w:tblHeader")))?;
            xml.write_event(Event::End(BytesEnd::new("w:trPr")))?;
        }
        for cell in row.cells() {
            xml.write_event(Event::Start(BytesStart::new("w:tc")))?;
            xml.write_event(Event::Start(BytesStart::new("w:tcPr")))?;
            let width = cell.width().value().to_string();
            let mut cell_width = BytesStart::new("w:tcW");
            cell_width.push_attribute(("w:w", width.as_str()));
            cell_width.push_attribute(("w:type", "dxa"));
            xml.write_event(Event::Empty(cell_width))?;
            xml.write_event(Event::End(BytesEnd::new("w:tcPr")))?;
            Self::write_paragraph(xml, cell.paragraph())?;
            xml.write_event(Event::End(BytesEnd::new("w:tc")))?;
        }
        xml.write_event(Event::End(BytesEnd::new("w:tr")))?;
        Ok(())
    }

    fn write_word_styles(archive: &mut ZipWriter<W>, styles: &WordStyles) -> Result<(), EmitError> {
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

    fn write_custom_paragraph_style<T: Write>(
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

    fn custom_paragraph_style_id(value: u32) -> String {
        format!("DslParagraph{}", value + 1)
    }

    fn write_on_off<T: Write>(xml: &mut Writer<T>, name: &str, enabled: bool) -> io::Result<()> {
        if enabled {
            xml.write_event(Event::Empty(BytesStart::new(name)))
        } else {
            Self::write_empty_value(xml, name, "0")
        }
    }

    fn write_word_theme(archive: &mut ZipWriter<W>, theme: &WordTheme) -> Result<(), EmitError> {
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

    fn write_theme_color<T: Write>(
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

    fn write_theme_font<T: Write>(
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

    fn write_theme_format_matrix<T: Write>(xml: &mut Writer<T>) -> io::Result<()> {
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

    fn write_theme_placeholder_fill<T: Write>(xml: &mut Writer<T>) -> io::Result<()> {
        xml.write_event(Event::Start(BytesStart::new("a:solidFill")))?;
        let mut color = BytesStart::new("a:schemeClr");
        color.push_attribute(("val", "phClr"));
        xml.write_event(Event::Empty(color))?;
        xml.write_event(Event::End(BytesEnd::new("a:solidFill")))
    }

    fn write_word_numbering(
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

    fn write_empty_value<T>(xml: &mut Writer<T>, name: &str, value: &str) -> io::Result<()>
    where
        T: Write,
    {
        let mut element = BytesStart::new(name);
        element.push_attribute(("w:val", value));
        xml.write_event(Event::Empty(element))
    }

    fn write_declaration<T>(xml: &mut Writer<T>) -> io::Result<()>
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

/// The completed destination and a stable list of emitted ZIP entries.
#[derive(Debug)]
pub struct EmitOutcome<W> {
    output: W,
    manifest: EmitManifest,
}

impl<W> EmitOutcome<W> {
    /// Returns the emitted package manifest.
    pub const fn manifest(&self) -> &EmitManifest {
        &self.manifest
    }

    /// Consumes the outcome and returns the destination.
    pub fn into_output(self) -> W {
        self.output
    }
}

/// Names every ZIP entry in emission order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmitManifest {
    entries: Vec<String>,
}

impl EmitManifest {
    fn new(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
        }
    }

    fn push(&mut self, entry: &str) {
        self.entries.push(entry.to_owned());
    }

    /// Returns entry names in ZIP order.
    pub fn entries(&self) -> &[String] {
        &self.entries
    }
}

/// Reports a failed XML or ZIP write without producing a successful package value.
#[derive(Debug)]
#[non_exhaustive]
pub enum EmitError {
    /// The destination rejected a write.
    Io(io::Error),
    /// The ZIP container could not be completed.
    Zip(zip::result::ZipError),
}

impl fmt::Display for EmitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "failed to write DOCX XML: {error}"),
            Self::Zip(error) => write!(formatter, "failed to write DOCX ZIP container: {error}"),
        }
    }
}

impl Error for EmitError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Zip(error) => Some(error),
        }
    }
}

impl From<io::Error> for EmitError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<zip::result::ZipError> for EmitError {
    fn from(error: zip::result::ZipError) -> Self {
        Self::Zip(error)
    }
}
