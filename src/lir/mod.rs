use crate::source::{DocumentSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan};
use std::error::Error;
use std::fmt;

const MAIN_DOCUMENT_NAME: PartName = PartName::new("/word/document.xml", "word/document.xml");
const MAIN_DOCUMENT_CONTENT_TYPE: ContentType = ContentType::new(
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
);
const OFFICE_DOCUMENT_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

/// A validated, immutable text node in the WordprocessingML vocabulary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Text(String);

impl Text {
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

/// A Word paragraph containing one text run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Paragraph {
    text: Text,
    origin: Option<ParagraphSourceOrigin>,
}

impl Paragraph {
    /// Creates a paragraph from validated text.
    pub const fn new(text: Text) -> Self {
        Self { text, origin: None }
    }

    pub(crate) const fn from_source(
        text: Text,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Self {
        Self {
            text,
            origin: Some(ParagraphSourceOrigin {
                span: origin,
                syntax,
            }),
        }
    }

    /// Returns the paragraph text.
    pub const fn text(&self) -> &Text {
        &self.text
    }

    /// Returns the originating DSL range for compiler-generated paragraphs.
    pub const fn origin(&self) -> Option<SourceSpan> {
        match self.origin {
            Some(origin) => Some(origin.span),
            None => None,
        }
    }

    /// Returns whether this paragraph was desugared from prose lines.
    pub const fn source_was_prose(&self) -> bool {
        matches!(
            self.origin,
            Some(ParagraphSourceOrigin {
                syntax: ParagraphSyntaxOrigin::Prose { .. },
                ..
            })
        )
    }

    /// Returns the number of prose lines folded into this paragraph.
    pub const fn source_line_count(&self) -> Option<u32> {
        match self.origin {
            Some(ParagraphSourceOrigin {
                syntax: ParagraphSyntaxOrigin::Prose { line_count, .. },
                ..
            }) => Some(line_count),
            _ => None,
        }
    }

    /// Returns how many folded prose lines used a leading escape.
    pub const fn escaped_source_line_count(&self) -> Option<u32> {
        match self.origin {
            Some(ParagraphSourceOrigin {
                syntax:
                    ParagraphSyntaxOrigin::Prose {
                        escaped_line_count, ..
                    },
                ..
            }) => Some(escaped_line_count),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ParagraphSourceOrigin {
    span: SourceSpan,
    syntax: ParagraphSyntaxOrigin,
}

/// The typed contents of a main WordprocessingML document part.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WordDocument {
    paragraphs: Vec<Paragraph>,
}

impl WordDocument {
    /// Creates an empty document body.
    pub const fn new() -> Self {
        Self {
            paragraphs: Vec::new(),
        }
    }

    pub(crate) const fn from_paragraphs(paragraphs: Vec<Paragraph>) -> Self {
        Self { paragraphs }
    }

    /// Appends a paragraph while preserving document order.
    #[must_use]
    pub fn with_paragraph(mut self, paragraph: Paragraph) -> Self {
        self.paragraphs.push(paragraph);
        self
    }

    /// Returns paragraphs in document order.
    pub fn paragraphs(&self) -> &[Paragraph] {
        &self.paragraphs
    }
}

/// A complete, validated plan for one minimal Word Transitional package.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackagePlan {
    parts: Vec<Part>,
    root_relationships: Vec<Relationship>,
    origin: Option<PackageSourceOrigin>,
}

impl PackagePlan {
    /// Creates a package with one main document part and its required root relationship.
    pub fn new(document: WordDocument) -> Self {
        let document_id = PartId::from_index(0);
        Self {
            parts: vec![Part::main_document(document)],
            root_relationships: vec![Relationship::office_document(document_id)],
            origin: None,
        }
    }

    pub(crate) fn from_source(
        document: WordDocument,
        origin: SourceSpan,
        syntax: DocumentSyntaxOrigin,
    ) -> Self {
        let document_id = PartId::from_index(0);
        Self {
            parts: vec![Part::main_document(document)],
            root_relationships: vec![Relationship::office_document(document_id)],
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

    pub(crate) fn root_relationships(&self) -> &[Relationship] {
        &self.root_relationships
    }

    pub(crate) fn part(&self, id: PartId) -> &Part {
        &self.parts[id.index()]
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
    const fn from_index(index: u32) -> Self {
        Self(index)
    }

    const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PartKind {
    MainDocument,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PartName {
    opc_name: &'static str,
    zip_name: &'static str,
}

impl PartName {
    const fn new(opc_name: &'static str, zip_name: &'static str) -> Self {
        Self { opc_name, zip_name }
    }

    pub(crate) const fn as_str(self) -> &'static str {
        self.opc_name
    }

    pub(crate) const fn zip_name(self) -> &'static str {
        self.zip_name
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

    pub(crate) const fn kind(&self) -> PartKind {
        self.kind
    }

    pub(crate) const fn name(&self) -> PartName {
        self.name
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
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RelationshipSource {
    PackageRoot,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RelationshipKind {
    OfficeDocument,
}

impl RelationshipKind {
    pub(crate) const fn type_uri(self) -> &'static str {
        match self {
            Self::OfficeDocument => OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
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
