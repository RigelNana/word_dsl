use crate::source::{DocumentSyntaxOrigin, SourceSpan};
use std::borrow::Cow;
use std::error::Error;
use std::fmt;

mod core_properties;
mod field;
mod image;
mod numbering;
mod run;
mod section;
mod settings;
mod style;

pub(crate) use core_properties::{CoreProperties, LanguageTag};
pub(crate) use field::{FieldRepresentation, WordField};
pub use image::{Emu, EmuSize, InlineImage};
pub(crate) use image::{ImageFormat, ImageHandle, WordImage};
pub(crate) use numbering::{
    AbstractNumberId, AbstractNumbering, NumberId, NumberingInstance, NumberingKind,
    NumberingLevel, NumberingReference, WordNumbering,
};
pub use run::{Paragraph, Run};
pub(crate) use run::{ParagraphProperties, WordOutlineLevel};
pub(crate) use section::{
    PageMargins, PageProperties, PageSize, SectionBreakKind, SectionColumns, SectionProperties,
};
pub(crate) use settings::WordSettings;
pub(crate) use style::{
    BuiltinParagraphStyle, ParagraphStyleReference, RgbColor, WordBaselinePosition,
    WordColorIntent, WordEmphasisMark, WordFontFamilyIntent, WordFontSize, WordParagraphAlignment,
    WordParagraphStyle, WordParagraphStyleId, WordParagraphStyleProperties, WordStyleFont,
    WordStyles, WordTheme, WordUnderlineStyle,
};

const MAIN_DOCUMENT_NAME: PartName = PartName::new("/word/document.xml", "word/document.xml");
const MAIN_DOCUMENT_CONTENT_TYPE: ContentType = ContentType::new(
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
);
const STYLES_NAME: PartName = PartName::new("/word/styles.xml", "word/styles.xml");
const STYLES_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml");
const THEME_NAME: PartName = PartName::new("/word/theme/theme1.xml", "word/theme/theme1.xml");
const THEME_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.theme+xml");
const NUMBERING_NAME: PartName = PartName::new("/word/numbering.xml", "word/numbering.xml");
const NUMBERING_CONTENT_TYPE: ContentType = ContentType::new(
    "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml",
);
const SETTINGS_NAME: PartName = PartName::new("/word/settings.xml", "word/settings.xml");
const SETTINGS_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml");
const CORE_PROPERTIES_NAME: PartName = PartName::new("/docProps/core.xml", "docProps/core.xml");
const CORE_PROPERTIES_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-package.core-properties+xml");
const OFFICE_DOCUMENT_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
const STYLES_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";
const THEME_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";
const NUMBERING_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering";
const SETTINGS_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings";
const IMAGE_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const CORE_PROPERTIES_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";

/// A validated, immutable text node in the WordprocessingML vocabulary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Text(String);

impl Text {
    pub(crate) const fn empty() -> Self {
        Self(String::new())
    }

    /// Creates text that can be represented by XML 1.0.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidText`] when `value` contains a character forbidden by XML 1.0.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidText> {
        let value = value.into();
        if let Some((character_index, (byte_index, character))) = value
            .char_indices()
            .enumerate()
            .find(|(_, (_, character))| !Self::is_xml_character(*character))
        {
            return Err(InvalidText {
                character,
                character_index,
                byte_index,
            });
        }
        Ok(Self(value))
    }

    /// Returns the validated text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn preserves_space(&self) -> bool {
        self.0
            .as_bytes()
            .first()
            .is_some_and(|byte| Self::is_xml_whitespace(*byte))
            || self
                .0
                .as_bytes()
                .last()
                .is_some_and(|byte| Self::is_xml_whitespace(*byte))
    }

    const fn is_xml_character(character: char) -> bool {
        matches!(character, '\u{9}' | '\u{A}' | '\u{D}')
            || matches!(character as u32, 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF)
    }

    const fn is_xml_whitespace(byte: u8) -> bool {
        matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
    }
}

impl AsRef<str> for Text {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl TryFrom<String> for Text {
    type Error = InvalidText;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for Text {
    type Error = InvalidText;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

/// Identifies the first XML 1.0 character that cannot be emitted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidText {
    character: char,
    character_index: usize,
    byte_index: usize,
}

impl InvalidText {
    /// Returns the rejected character.
    pub const fn character(&self) -> char {
        self.character
    }

    /// Returns the zero-based Unicode scalar index of the rejected character.
    pub const fn character_index(&self) -> usize {
        self.character_index
    }

    /// Returns the zero-based UTF-8 byte index of the rejected character.
    pub const fn byte_index(&self) -> usize {
        self.byte_index
    }
}

impl fmt::Display for InvalidText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "character U+{:04X} at scalar index {} is not allowed by XML 1.0",
            self.character as u32, self.character_index
        )
    }
}

impl Error for InvalidText {}

/// One body child in main-document order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DocumentBlock {
    /// A Word paragraph.
    Paragraph(Paragraph),
    /// A fixed-layout Word table.
    Table(Table),
    /// An inline DrawingML image in its own Word paragraph.
    InlineImage(InlineImage),
}

/// The typed contents of a main WordprocessingML document part.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WordDocument {
    blocks: Vec<DocumentBlock>,
    final_section: Option<SectionProperties>,
}

impl WordDocument {
    /// Creates an empty document body.
    pub const fn new() -> Self {
        Self {
            blocks: Vec::new(),
            final_section: None,
        }
    }

    pub(crate) const fn from_blocks(
        blocks: Vec<DocumentBlock>,
        final_section: Option<SectionProperties>,
    ) -> Self {
        Self {
            blocks,
            final_section,
        }
    }

    /// Appends a paragraph while preserving document order.
    #[must_use]
    pub fn with_paragraph(mut self, paragraph: Paragraph) -> Self {
        self.blocks.push(DocumentBlock::Paragraph(paragraph));
        self
    }

    /// Appends a fixed-layout table while preserving document order.
    #[must_use]
    pub fn with_table(mut self, table: Table) -> Self {
        self.blocks.push(DocumentBlock::Table(table));
        self
    }

    /// Appends an inline image paragraph while preserving document order.
    #[must_use]
    pub fn with_inline_image(mut self, image: InlineImage) -> Self {
        self.blocks.push(DocumentBlock::InlineImage(image));
        self
    }

    /// Returns body children in document order.
    pub fn blocks(&self) -> &[DocumentBlock] {
        &self.blocks
    }
    pub(crate) const fn final_section(&self) -> Option<SectionProperties> {
        self.final_section
    }

    /// Iterates over paragraphs, excluding paragraphs nested inside tables.
    pub fn paragraphs(&self) -> impl Iterator<Item = &Paragraph> {
        self.blocks.iter().filter_map(|block| match block {
            DocumentBlock::Paragraph(paragraph) => Some(paragraph),
            DocumentBlock::Table(_) => None,
            DocumentBlock::InlineImage(_) => None,
        })
    }
    pub(crate) fn requires_field_update(&self) -> bool {
        self.blocks.iter().any(|block| match block {
            DocumentBlock::Paragraph(paragraph) => paragraph
                .runs()
                .iter()
                .filter_map(Run::field)
                .any(WordField::is_dirty),
            DocumentBlock::Table(table) => table
                .header
                .iter()
                .chain(table.rows.iter())
                .flat_map(|row| row.cells.iter())
                .flat_map(|cell| cell.paragraph.runs())
                .filter_map(Run::field)
                .any(WordField::is_dirty),
            DocumentBlock::InlineImage(_) => false,
        })
    }
}

/// A non-negative table measurement in twentieths of a point.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Twips(u32);

impl Twips {
    pub(crate) const fn from_validated(value: u32) -> Self {
        Self(value)
    }

    /// Returns the measurement in twentieths of a point.
    pub const fn value(self) -> u32 {
        self.0
    }
}

/// A complete fixed-layout table grid.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableGrid {
    columns: Vec<Twips>,
}

impl TableGrid {
    pub(crate) const fn from_validated(columns: Vec<Twips>) -> Self {
        Self { columns }
    }

    /// Returns all grid-column widths in order.
    pub fn columns(&self) -> &[Twips] {
        &self.columns
    }
}

/// A fixed-layout Word table.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Table {
    width: Twips,
    grid: TableGrid,
    header: Option<TableRow>,
    rows: Vec<TableRow>,
    origin: SourceSpan,
}

impl Table {
    pub(crate) const fn from_source(
        width: Twips,
        grid: TableGrid,
        header: Option<TableRow>,
        rows: Vec<TableRow>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            width,
            grid,
            header,
            rows,
            origin,
        }
    }

    pub(crate) const fn width(&self) -> Twips {
        self.width
    }

    pub(crate) const fn grid(&self) -> &TableGrid {
        &self.grid
    }

    pub(crate) const fn header(&self) -> Option<&TableRow> {
        self.header.as_ref()
    }

    pub(crate) fn rows(&self) -> &[TableRow] {
        &self.rows
    }

    /// Returns the originating DSL range.
    pub const fn origin(&self) -> SourceSpan {
        self.origin
    }
}

/// One fixed-table row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableRow {
    cells: Vec<TableCell>,
    origin: SourceSpan,
}

impl TableRow {
    pub(crate) const fn from_source(cells: Vec<TableCell>, origin: SourceSpan) -> Self {
        Self { cells, origin }
    }

    pub(crate) fn cells(&self) -> &[TableCell] {
        &self.cells
    }
}

/// One fixed-table cell containing its required final paragraph.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableCell {
    width: Twips,
    paragraph: Paragraph,
    origin: SourceSpan,
}

impl TableCell {
    pub(crate) const fn from_source(
        width: Twips,
        paragraph: Paragraph,
        origin: SourceSpan,
    ) -> Self {
        Self {
            width,
            paragraph,
            origin,
        }
    }

    pub(crate) const fn width(&self) -> Twips {
        self.width
    }

    pub(crate) const fn paragraph(&self) -> &Paragraph {
        &self.paragraph
    }
}

pub(crate) struct SourcePackageParts {
    pub(crate) document: WordDocument,
    pub(crate) styles: Option<WordStyles>,
    pub(crate) theme: Option<WordTheme>,
    pub(crate) numbering: Option<WordNumbering>,
    pub(crate) settings: Option<WordSettings>,
    pub(crate) core_properties: Option<CoreProperties>,
    pub(crate) images: Vec<WordImage>,
}

/// A complete, validated plan for one minimal Word Transitional package.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackagePlan {
    parts: Vec<Part>,
    relationships: Vec<Relationship>,
    image_relationship_ids: Vec<u32>,
    origin: Option<PackageSourceOrigin>,
}

impl PackagePlan {
    /// Creates a package with one main document part and its required root relationship.
    pub fn new(document: WordDocument) -> Self {
        let document_id = PartId::from_index(0);
        Self {
            parts: vec![Part::main_document(document)],
            relationships: vec![Relationship::office_document(document_id)],
            origin: None,
            image_relationship_ids: Vec::new(),
        }
    }

    pub(crate) fn from_source(
        source: SourcePackageParts,
        origin: SourceSpan,
        syntax: DocumentSyntaxOrigin,
    ) -> Self {
        let SourcePackageParts {
            document,
            styles,
            theme,
            numbering,
            settings,
            core_properties,
            images,
        } = source;
        let document_id = PartId::from_index(0);
        let mut parts = vec![Part::main_document(document)];
        let mut relationships = vec![Relationship::office_document(document_id)];
        let mut image_relationship_ids = Vec::with_capacity(images.len());
        if let Some(theme) = theme {
            let theme_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::theme(theme));
            relationships.push(Relationship::theme(document_id, theme_id));
        }
        if let Some(styles) = styles {
            let styles_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::styles(styles));
            relationships.push(Relationship::styles(document_id, styles_id));
        }
        if let Some(numbering) = numbering {
            let numbering_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::numbering(numbering));
            relationships.push(Relationship::numbering(document_id, numbering_id));
        }
        if let Some(settings) = settings {
            let settings_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::settings(settings));
            relationships.push(Relationship::settings(document_id, settings_id));
        }
        if let Some(core_properties) = core_properties {
            let core_properties_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::core_properties(core_properties));
            relationships.push(Relationship::core_properties(core_properties_id));
        }
        for (index, image) in images.into_iter().enumerate() {
            let image_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::image(index, image));
            let relationship_id = relationships
                .iter()
                .filter(|relationship| {
                    relationship.source() == RelationshipSource::Part(document_id)
                })
                .count() as u32
                + 1;
            relationships.push(Relationship::image(document_id, image_id));
            image_relationship_ids.push(relationship_id);
        }
        Self {
            parts,
            relationships,
            image_relationship_ids,
            origin: Some(PackageSourceOrigin {
                span: origin,
                syntax,
            }),
        }
    }

    /// Returns the originating DSL range for compiler-generated packages.
    pub const fn origin(&self) -> Option<SourceSpan> {
        match self.origin {
            Some(origin) => Some(origin.span),
            None => None,
        }
    }

    /// Returns whether the source omitted its outer `document` construct.
    pub const fn source_used_implicit_document(&self) -> bool {
        matches!(
            self.origin,
            Some(PackageSourceOrigin {
                syntax: DocumentSyntaxOrigin::Implicit,
                ..
            })
        )
    }

    pub(crate) fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub(crate) fn relationships_from(
        &self,
        source: RelationshipSource,
    ) -> impl Iterator<Item = &Relationship> {
        self.relationships
            .iter()
            .filter(move |relationship| relationship.source() == source)
    }

    pub(crate) fn part(&self, id: PartId) -> &Part {
        &self.parts[id.index()]
    }

    pub(crate) fn image_relationship_id(&self, image: ImageHandle) -> u32 {
        self.image_relationship_ids[image.index()]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PackageSourceOrigin {
    span: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct PartId(u32);

impl PartId {
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
    }

    const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PartKind {
    MainDocument,
    Styles,
    Theme,
    Numbering,
    Image,
    Settings,
    CoreProperties,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PartName {
    opc_name: Cow<'static, str>,
    zip_name: Cow<'static, str>,
}

impl PartName {
    const fn new(opc_name: &'static str, zip_name: &'static str) -> Self {
        Self {
            opc_name: Cow::Borrowed(opc_name),
            zip_name: Cow::Borrowed(zip_name),
        }
    }

    fn image(index: usize, extension: &str) -> Self {
        let number = index + 1;
        Self {
            opc_name: Cow::Owned(format!("/word/media/image{number}.{extension}")),
            zip_name: Cow::Owned(format!("word/media/image{number}.{extension}")),
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        self.opc_name.as_ref()
    }

    pub(crate) fn zip_name(&self) -> &str {
        self.zip_name.as_ref()
    }

    pub(crate) fn relationships_zip_name(&self) -> String {
        let (directory, file_name) = self
            .zip_name()
            .rsplit_once('/')
            .unwrap_or(("", self.zip_name()));
        if directory.is_empty() {
            format!("_rels/{file_name}.rels")
        } else {
            format!("{directory}/_rels/{file_name}.rels")
        }
    }

    pub(crate) fn relative_target_from(&self, source: &Self) -> String {
        let source_directory = source
            .zip_name()
            .rsplit_once('/')
            .map_or("", |(directory, _)| directory);
        let mut common_depth = 0;
        for (source_component, target_component) in source_directory
            .split('/')
            .filter(|component| !component.is_empty())
            .zip(
                self.zip_name()
                    .split('/')
                    .filter(|component| !component.is_empty()),
            )
        {
            if source_component != target_component {
                break;
            }
            common_depth += 1;
        }

        let source_depth = source_directory
            .split('/')
            .filter(|component| !component.is_empty())
            .count();
        let mut relative = String::new();
        for _ in common_depth..source_depth {
            relative.push_str("../");
        }
        for (index, component) in self
            .zip_name()
            .split('/')
            .filter(|component| !component.is_empty())
            .skip(common_depth)
            .enumerate()
        {
            if index > 0 {
                relative.push('/');
            }
            relative.push_str(component);
        }
        relative
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ContentType(&'static str);

impl ContentType {
    const fn new(value: &'static str) -> Self {
        Self(value)
    }

    pub(crate) const fn as_str(self) -> &'static str {
        self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Part {
    kind: PartKind,
    name: PartName,
    content_type: ContentType,
    body: PartBody,
}

impl Part {
    fn main_document(document: WordDocument) -> Self {
        Self {
            kind: PartKind::MainDocument,
            name: MAIN_DOCUMENT_NAME,
            content_type: MAIN_DOCUMENT_CONTENT_TYPE,
            body: PartBody::MainDocument(document),
        }
    }

    fn styles(styles: WordStyles) -> Self {
        Self {
            kind: PartKind::Styles,
            name: STYLES_NAME,
            content_type: STYLES_CONTENT_TYPE,
            body: PartBody::Styles(styles),
        }
    }
    fn theme(theme: WordTheme) -> Self {
        Self {
            kind: PartKind::Theme,
            name: THEME_NAME,
            content_type: THEME_CONTENT_TYPE,
            body: PartBody::Theme(theme),
        }
    }

    fn numbering(numbering: WordNumbering) -> Self {
        Self {
            kind: PartKind::Numbering,
            name: NUMBERING_NAME,
            content_type: NUMBERING_CONTENT_TYPE,
            body: PartBody::Numbering(numbering),
        }
    }

    fn settings(settings: WordSettings) -> Self {
        Self {
            kind: PartKind::Settings,
            name: SETTINGS_NAME,
            content_type: SETTINGS_CONTENT_TYPE,
            body: PartBody::Settings(settings),
        }
    }
    fn core_properties(core_properties: CoreProperties) -> Self {
        Self {
            kind: PartKind::CoreProperties,
            name: CORE_PROPERTIES_NAME,
            content_type: CORE_PROPERTIES_CONTENT_TYPE,
            body: PartBody::CoreProperties(core_properties),
        }
    }

    fn image(index: usize, image: WordImage) -> Self {
        let extension = image.format().extension();
        Self {
            kind: PartKind::Image,
            name: PartName::image(index, extension),
            content_type: ContentType::new(image.format().content_type()),
            body: PartBody::Image(image),
        }
    }

    pub(crate) const fn kind(&self) -> PartKind {
        self.kind
    }

    pub(crate) const fn name(&self) -> &PartName {
        &self.name
    }

    pub(crate) const fn content_type(&self) -> ContentType {
        self.content_type
    }

    pub(crate) const fn body(&self) -> &PartBody {
        &self.body
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum PartBody {
    MainDocument(WordDocument),
    Styles(WordStyles),
    Theme(WordTheme),
    Numbering(WordNumbering),
    Image(WordImage),
    Settings(WordSettings),
    CoreProperties(CoreProperties),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RelationshipSource {
    PackageRoot,
    Part(PartId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RelationshipKind {
    OfficeDocument,
    Styles,
    Theme,
    Numbering,
    Image,
    Settings,
    CoreProperties,
}

impl RelationshipKind {
    pub(crate) const fn type_uri(self) -> &'static str {
        match self {
            Self::OfficeDocument => OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
            Self::Styles => STYLES_RELATIONSHIP_TYPE,
            Self::Theme => THEME_RELATIONSHIP_TYPE,
            Self::Numbering => NUMBERING_RELATIONSHIP_TYPE,
            Self::Image => IMAGE_RELATIONSHIP_TYPE,
            Self::Settings => SETTINGS_RELATIONSHIP_TYPE,
            Self::CoreProperties => CORE_PROPERTIES_RELATIONSHIP_TYPE,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RelationshipTarget {
    Internal(PartId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Relationship {
    source: RelationshipSource,
    kind: RelationshipKind,
    target: RelationshipTarget,
}

impl Relationship {
    const fn office_document(document: PartId) -> Self {
        Self {
            source: RelationshipSource::PackageRoot,
            kind: RelationshipKind::OfficeDocument,
            target: RelationshipTarget::Internal(document),
        }
    }

    const fn core_properties(core_properties: PartId) -> Self {
        Self {
            source: RelationshipSource::PackageRoot,
            kind: RelationshipKind::CoreProperties,
            target: RelationshipTarget::Internal(core_properties),
        }
    }

    const fn styles(document: PartId, styles: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Styles,
            target: RelationshipTarget::Internal(styles),
        }
    }
    const fn theme(document: PartId, theme: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Theme,
            target: RelationshipTarget::Internal(theme),
        }
    }

    const fn numbering(document: PartId, numbering: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Numbering,
            target: RelationshipTarget::Internal(numbering),
        }
    }
    const fn settings(document: PartId, settings: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Settings,
            target: RelationshipTarget::Internal(settings),
        }
    }

    const fn image(document: PartId, image: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Image,
            target: RelationshipTarget::Internal(image),
        }
    }

    pub(crate) const fn source(self) -> RelationshipSource {
        self.source
    }

    pub(crate) const fn kind(self) -> RelationshipKind {
        self.kind
    }

    pub(crate) const fn target(self) -> RelationshipTarget {
        self.target
    }
}
