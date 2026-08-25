use super::*;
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
                .header()
                .into_iter()
                .chain(table.rows())
                .flat_map(TableRow::cells)
                .flat_map(|cell| cell.paragraph().runs())
                .filter_map(Run::field)
                .any(WordField::is_dirty),
            DocumentBlock::InlineImage(_) => false,
        })
    }
}
