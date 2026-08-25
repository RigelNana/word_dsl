use std::error::Error;
use std::fmt;
use std::io::{self, Seek, Write};

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

use crate::lir::{
    PackagePlan, Part, PartBody, PartKind, RelationshipSource, RelationshipTarget, WordDocument,
};

const CONTENT_TYPES_ENTRY: &str = "[Content_Types].xml";
const PACKAGE_RELATIONSHIPS_ENTRY: &str = "_rels/.rels";
const CONTENT_TYPES_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/package/2006/content-types";
const RELATIONSHIPS_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships";
const WORDPROCESSINGML_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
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
        let mut manifest = EmitManifest::new(package.parts().len() + 2);

        Self::start_entry(&mut archive, CONTENT_TYPES_ENTRY)?;
        Self::write_content_types(&mut archive, package)?;
        manifest.push(CONTENT_TYPES_ENTRY);

        Self::start_entry(&mut archive, PACKAGE_RELATIONSHIPS_ENTRY)?;
        Self::write_package_relationships(&mut archive, package)?;
        manifest.push(PACKAGE_RELATIONSHIPS_ENTRY);

        for part in package.parts() {
            Self::start_entry(&mut archive, part.name().zip_name())?;
            Self::write_part(&mut archive, part)?;
            manifest.push(part.name().zip_name());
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
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;

        let mut relationships = BytesStart::new("Relationships");
        relationships.push_attribute(("xmlns", RELATIONSHIPS_NAMESPACE));
        xml.write_event(Event::Start(relationships))?;

        for (index, relationship) in package.root_relationships().iter().enumerate() {
            match relationship.source() {
                RelationshipSource::PackageRoot => {}
            }
            let RelationshipTarget::Internal(target) = relationship.target();
            let target = package.part(target).name().zip_name();
            let id = format!("rId{}", index + 1);
            let mut element = BytesStart::new("Relationship");
            element.push_attribute(("Id", id.as_str()));
            element.push_attribute(("Type", relationship.kind().type_uri()));
            element.push_attribute(("Target", target));
            xml.write_event(Event::Empty(element))?;
        }

        xml.write_event(Event::End(BytesEnd::new("Relationships")))?;
        Ok(())
    }

    fn write_part(archive: &mut ZipWriter<W>, part: &Part) -> Result<(), EmitError> {
        match (part.kind(), part.body()) {
            (PartKind::MainDocument, PartBody::MainDocument(document)) => {
                Self::write_word_document(archive, document)
            }
        }
    }

    fn write_word_document(
        archive: &mut ZipWriter<W>,
        document: &WordDocument,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;

        let mut root = BytesStart::new("w:document");
        root.push_attribute(("xmlns:w", WORDPROCESSINGML_NAMESPACE));
        root.push_attribute(("w:conformance", "transitional"));
        xml.write_event(Event::Start(root))?;
        xml.write_event(Event::Start(BytesStart::new("w:body")))?;

        for paragraph in document.paragraphs() {
            xml.write_event(Event::Start(BytesStart::new("w:p")))?;
            for run in paragraph.runs() {
                xml.write_event(Event::Start(BytesStart::new("w:r")))?;
                if run.is_bold() || run.is_italic() {
                    xml.write_event(Event::Start(BytesStart::new("w:rPr")))?;
                    if run.is_bold() {
                        xml.write_event(Event::Empty(BytesStart::new("w:b")))?;
                    }
                    if run.is_italic() {
                        xml.write_event(Event::Empty(BytesStart::new("w:i")))?;
                    }
                    xml.write_event(Event::End(BytesEnd::new("w:rPr")))?;
                }

                let mut text = BytesStart::new("w:t");
                if run.text().preserves_space() {
                    text.push_attribute(("xml:space", "preserve"));
                }
                xml.write_event(Event::Start(text))?;
                xml.write_event(Event::Text(BytesText::new(run.text().as_str())))?;
                xml.write_event(Event::End(BytesEnd::new("w:t")))?;
                xml.write_event(Event::End(BytesEnd::new("w:r")))?;
            }
            xml.write_event(Event::End(BytesEnd::new("w:p")))?;
        }

        xml.write_event(Event::End(BytesEnd::new("w:body")))?;
        xml.write_event(Event::End(BytesEnd::new("w:document")))?;
        Ok(())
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
