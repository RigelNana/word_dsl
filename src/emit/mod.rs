use std::error::Error;
use std::fmt;
use std::io::{self, Seek, Write};

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

mod document;
mod numbering;
mod package;
mod paragraph;
mod style;
mod theme;
mod xml;

use crate::lir::{
    BuiltinParagraphStyle, CoreProperties, DocumentBlock, FieldRepresentation, InlineImage,
    NumberingKind, PackagePlan, Paragraph, ParagraphStyleReference, Part, PartBody, PartId,
    PartKind, RelationshipSource, RelationshipTarget, Run, SectionBreakKind, SectionProperties,
    Table, TableRow, Text, WordBaselinePosition, WordColorIntent, WordDocument, WordEmphasisMark,
    WordField, WordFontFamilyIntent, WordLineSpacing, WordNumbering, WordParagraphAlignment,
    WordParagraphStyle, WordSettings, WordStyles, WordTabAlignment, WordTabLeader, WordTableLayout,
    WordTableWidth, WordTheme, WordUnderlineStyle, WordVerticalMerge,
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
