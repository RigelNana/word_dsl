use super::*;
#[allow(clippy::large_enum_variant)]
/// One body child in main-document order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DocumentBlock {
    /// A Word paragraph.
    Paragraph(Paragraph),
    /// A fixed-layout Word table.
    Table(Table),
    /// An inline DrawingML image in its own Word paragraph.
    InlineImage(InlineImage),
    /// A floating DrawingML text box in its own Word paragraph.
    Textbox(super::WordTextbox),
    /// A block-level structured document tag wrapping body children.
    ContentControl(super::WordContentControl),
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

    /// Appends a floating text box paragraph while preserving document order.
    #[must_use]
    pub fn with_textbox(mut self, textbox: super::WordTextbox) -> Self {
        self.blocks.push(DocumentBlock::Textbox(textbox));
        self
    }

    /// Returns body children in document order.
    pub fn blocks(&self) -> &[DocumentBlock] {
        &self.blocks
    }
    pub(crate) const fn final_section(&self) -> Option<SectionProperties> {
        self.final_section
    }

    /// Iterates over paragraphs, excluding paragraphs nested inside tables or text boxes.
    pub fn paragraphs(&self) -> impl Iterator<Item = &Paragraph> {
        let mut paragraphs = Vec::new();
        collect_paragraphs(&self.blocks, &mut paragraphs);
        paragraphs.into_iter()
    }
    pub(crate) fn requires_field_update(&self) -> bool {
        blocks_require_field_update(&self.blocks)
    }

    pub(crate) fn image_handles(&self) -> impl Iterator<Item = ImageHandle> + '_ {
        block_image_handles(&self.blocks)
    }

    pub(crate) fn external_hyperlinks(&self) -> Vec<Text> {
        let mut urls = Vec::new();
        DocumentBlock::collect_external_hyperlinks(&self.blocks, &mut urls);
        urls
    }
}

impl DocumentBlock {
    pub(crate) fn collect_external_hyperlinks(blocks: &[Self], out: &mut Vec<Text>) {
        for block in blocks {
            match block {
                Self::Paragraph(paragraph) => {
                    for marker in paragraph.range_markers() {
                        let (_, kind) = marker.parts();
                        if let RangeMarkerKind::HyperlinkStart(link) = kind
                            && let WordHyperlinkTarget::External(url) = link.target()
                        {
                            out.push(url.clone());
                        }
                    }
                }
                Self::Table(table) => {
                    for cell in table
                        .header()
                        .into_iter()
                        .chain(table.rows())
                        .flat_map(TableRow::cells)
                    {
                        Self::collect_external_hyperlinks(cell.blocks(), out);
                    }
                }
                Self::Textbox(textbox) => {
                    Self::collect_external_hyperlinks(textbox.blocks(), out);
                }
                Self::ContentControl(control) => {
                    Self::collect_external_hyperlinks(control.blocks(), out);
                }
                Self::InlineImage(_) => {}
            }
        }
    }
}

pub(crate) fn blocks_require_field_update(blocks: &[DocumentBlock]) -> bool {
    blocks.iter().any(|block| match block {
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
            .any(|cell| blocks_require_field_update(cell.blocks())),
        DocumentBlock::InlineImage(_) => false,
        DocumentBlock::Textbox(textbox) => blocks_require_field_update(textbox.blocks()),
        DocumentBlock::ContentControl(control) => blocks_require_field_update(control.blocks()),
    })
}

pub(crate) fn block_image_handles(
    blocks: &[DocumentBlock],
) -> impl Iterator<Item = ImageHandle> + '_ {
    let mut handles = Vec::new();
    collect_image_handles(blocks, &mut handles);
    handles.into_iter()
}

fn collect_image_handles(blocks: &[DocumentBlock], out: &mut Vec<ImageHandle>) {
    for block in blocks {
        match block {
            DocumentBlock::InlineImage(image) => out.push(image.image()),
            DocumentBlock::Table(table) => {
                for cell in table
                    .header()
                    .into_iter()
                    .chain(table.rows())
                    .flat_map(TableRow::cells)
                {
                    collect_image_handles(cell.blocks(), out);
                }
            }
            DocumentBlock::Textbox(textbox) => collect_image_handles(textbox.blocks(), out),
            DocumentBlock::ContentControl(control) => {
                collect_image_handles(control.blocks(), out);
            }
            DocumentBlock::Paragraph(paragraph) => {
                for run in paragraph.runs() {
                    if let Some(drawing) = run.drawing() {
                        out.push(drawing.image());
                    }
                }
            }
        }
    }
}

fn collect_paragraphs<'a>(blocks: &'a [DocumentBlock], out: &mut Vec<&'a Paragraph>) {
    for block in blocks {
        match block {
            DocumentBlock::Paragraph(paragraph) => out.push(paragraph),
            DocumentBlock::ContentControl(control) => {
                collect_paragraphs(control.blocks(), out);
            }
            DocumentBlock::Table(_) | DocumentBlock::InlineImage(_) | DocumentBlock::Textbox(_) => {
            }
        }
    }
}

/// Collects the MCE extension namespaces required by a block story.
pub(crate) fn blocks_mce_namespaces(blocks: &[DocumentBlock]) -> super::MceNamespaces {
    let mut mce = super::MceNamespaces::default();
    for block in blocks {
        match block {
            DocumentBlock::Paragraph(paragraph) => {
                for marker in paragraph.range_markers() {
                    let (_, kind) = marker.parts();
                    if let super::RangeMarkerKind::ContentControlStart(properties) = kind {
                        mce.extend(properties.mce_namespaces());
                    }
                }
            }
            DocumentBlock::Table(table) => {
                for row in table.header().into_iter().chain(table.rows()) {
                    if let Some(control) = row.control() {
                        mce.extend(control.mce_namespaces());
                    }
                    for cell in row.cells() {
                        if let Some(control) = cell.control() {
                            mce.extend(control.mce_namespaces());
                        }
                        mce.extend(blocks_mce_namespaces(cell.blocks()));
                    }
                }
            }
            DocumentBlock::InlineImage(_) => {}
            DocumentBlock::Textbox(textbox) => {
                mce.extend(blocks_mce_namespaces(textbox.blocks()));
            }
            DocumentBlock::ContentControl(control) => {
                mce.extend(control.properties().mce_namespaces());
                mce.extend(blocks_mce_namespaces(control.blocks()));
            }
        }
    }
    mce
}
