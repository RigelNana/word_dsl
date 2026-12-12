use std::error::Error;
use std::fmt;
use std::io::{self, Seek, Write};

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
mod comment;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

mod document;
mod math;
mod note;
mod numbering;
mod package;
mod paragraph;
mod sdt;
mod style;
mod table;
mod theme;
mod xml;

use crate::lir::{
    BuiltinParagraphStyle, CoreProperties, DocumentBlock, DocumentGridType, FieldRepresentation,
    HeaderFooterKind, HeaderFooterPart, InlineImage, LineNumberRestart, MceNamespaces,
    OmmlBarPosition, OmmlFractionType, OmmlMatrixAlign, OmmlNode, OmmlRun, OmmlScript, OmmlStyle,
    PackagePlan, PageNumberFormat, PageOrientation, Paragraph, ParagraphStyleReference, Part,
    PartBody, PartId, PartKind, RangeMarkerKind, RelationshipSource, RelationshipTarget, RgbColor,
    Run, SectionBreakKind, SectionProperties, Table, TableCell, TableRow, Text,
    WordBaselinePosition, WordBorderStyle, WordBreak, WordBreakClear, WordCharacterStyle,
    WordChoiceItem, WordColorIntent, WordComments, WordContentControl, WordContentControlKind,
    WordContentControlProperties, WordCustomXmlProperties, WordCustomXmlStore, WordDocument,
    WordEmphasisMark, WordField, WordFontFamilyIntent, WordFontFamilyPlan, WordFontSize,
    WordHighlightColor, WordHyperlinkTarget, WordHyphenation, WordImageAlignment,
    WordLineNumbering, WordLineSpacing, WordMath, WordMathAlignment, WordMathBreakBinary,
    WordMathBreakBinarySub, WordMathLimitLocation, WordMathSettings, WordNote, WordNoteBody,
    WordNoteKind, WordNotes, WordNumbering, WordOutlineLevel, WordParagraphAlignment,
    WordParagraphColor, WordParagraphDirection, WordParagraphStyle, WordPunctuationCompression,
    WordSettings, WordShadingPattern, WordStyleFont, WordStyles, WordTabAlignment, WordTabLeader,
    WordTableLayout, WordTableWidth, WordTextAlignment, WordTextDirection, WordTheme,
    WordUnderlineColor, WordUnderlineStyle, WordVerticalMerge, blocks_mce_namespaces,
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
const WORDPROCESSING_SHAPE_NAMESPACE: &str =
    "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";
const MARKUP_COMPATIBILITY_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/markup-compatibility/2006";
const WORDPROCESSING_2010_NAMESPACE: &str = "http://schemas.microsoft.com/office/word/2010/wordml";
const WORDPROCESSING_2012_NAMESPACE: &str = "http://schemas.microsoft.com/office/word/2012/wordml";
const CUSTOM_XML_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/customXml";
const OFFICE_MATH_NAMESPACE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";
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
    pub fn emit(mut self, package: &PackagePlan) -> Result<EmitOutcome<W>, EmitError> {
        let start_position = self.output.stream_position().unwrap_or(0);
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
            let part_id = PartId::from_index(index as u32);
            Self::start_entry(&mut archive, part.name().zip_name())?;
            Self::write_part(&mut archive, package, part_id, part)?;
            manifest.push(part.name().zip_name());

            let source = RelationshipSource::Part(part_id);
            if package.relationships_from(source).next().is_some() {
                let entry = part.name().relationships_zip_name();
                Self::start_entry(&mut archive, &entry)?;
                Self::write_relationships(&mut archive, package, source)?;
                manifest.push(&entry);
            }
        }

        let mut output = archive.finish()?;
        let end_position = output.stream_position().unwrap_or(start_position);
        manifest.byte_len = end_position.saturating_sub(start_position);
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
    byte_len: u64,
}

impl EmitManifest {
    fn new(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
            byte_len: 0,
        }
    }

    fn push(&mut self, entry: &str) {
        self.entries.push(entry.to_owned());
    }

    /// Returns entry names in ZIP order.
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    /// Returns the total written archive size in bytes.
    pub const fn byte_len(&self) -> u64 {
        self.byte_len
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
