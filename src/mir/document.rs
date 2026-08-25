use crate::source::{DocumentSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan};

use super::{CorePropertiesPlan, NumberingCatalog, NumberingReference, Run};

pub(crate) struct Document {
    core_properties: Option<CorePropertiesPlan>,
    sections: Vec<Section>,
    styles: WordStyleCatalog,
    numbering: NumberingCatalog,
    images: super::ImageResourceCatalog,
    origin: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

impl Document {
    pub(crate) const fn new(
        core_properties: Option<CorePropertiesPlan>,
        sections: Vec<Section>,
        styles: WordStyleCatalog,
        numbering: NumberingCatalog,
        images: super::ImageResourceCatalog,
        origin: SourceSpan,
        syntax: DocumentSyntaxOrigin,
    ) -> Self {
        Self {
            core_properties,
            sections,
            styles,
            numbering,
            images,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<Section>,
        Option<CorePropertiesPlan>,
        WordStyleCatalog,
        NumberingCatalog,
        super::ImageResourceCatalog,
        SourceSpan,
        DocumentSyntaxOrigin,
    ) {
        (
            self.sections,
            self.core_properties,
            self.styles,
            self.numbering,
            self.images,
            self.origin,
            self.syntax,
        )
    }
}

pub(crate) struct Section {
    body: Story,
    properties: Option<SectionPropertiesPlan>,
    origin: SourceSpan,
}

impl Section {
    pub(crate) const fn new(
        body: Story,
        properties: Option<SectionPropertiesPlan>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            body,
            properties,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (Story, Option<SectionPropertiesPlan>, SourceSpan) {
        (self.body, self.properties, self.origin)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SectionPropertiesPlan {
    page: Option<WordPagePlan>,
    columns: Option<WordColumnPlan>,
    break_to_next: SectionBreakKind,
}

impl SectionPropertiesPlan {
    pub(crate) const fn new(
        page: Option<WordPagePlan>,
        columns: Option<WordColumnPlan>,
        break_to_next: SectionBreakKind,
    ) -> Self {
        Self {
            page,
            columns,
            break_to_next,
        }
    }

    pub(crate) const fn into_parts(
        self,
    ) -> (
        Option<WordPagePlan>,
        Option<WordColumnPlan>,
        SectionBreakKind,
    ) {
        (self.page, self.columns, self.break_to_next)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SectionBreakKind {
    NextPage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordPagePlan {
    size: WordPageSize,
    margins: WordPageMargins,
}

impl WordPagePlan {
    pub(crate) const fn new(size: WordPageSize, margins: WordPageMargins) -> Self {
        Self { size, margins }
    }

    pub(crate) const fn into_parts(self) -> (WordPageSize, WordPageMargins) {
        (self.size, self.margins)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordPageSize {
    width: Twips,
    height: Twips,
}

impl WordPageSize {
    pub(crate) const fn new(width: Twips, height: Twips) -> Self {
        Self { width, height }
    }

    pub(crate) const fn into_parts(self) -> (Twips, Twips) {
        (self.width, self.height)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordPageMargins {
    top: Twips,
    right: Twips,
    bottom: Twips,
    left: Twips,
    header: Twips,
    footer: Twips,
    gutter: Twips,
}

impl WordPageMargins {
    pub(crate) const fn new(top: Twips, right: Twips, bottom: Twips, left: Twips) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
            header: Twips::from_rounded(720),
            footer: Twips::from_rounded(720),
            gutter: Twips::from_rounded(0),
        }
    }

    pub(crate) const fn into_parts(self) -> (Twips, Twips, Twips, Twips, Twips, Twips, Twips) {
        (
            self.top,
            self.right,
            self.bottom,
            self.left,
            self.header,
            self.footer,
            self.gutter,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordColumnPlan(u16);

impl WordColumnPlan {
    pub(crate) const fn from_validated(count: u16) -> Self {
        Self(count)
    }

    pub(crate) const fn count(self) -> u16 {
        self.0
    }
}

pub(crate) struct Story {
    blocks: Vec<Block>,
}

impl Story {
    pub(crate) const fn new(blocks: Vec<Block>) -> Self {
        Self { blocks }
    }

    pub(crate) fn into_blocks(self) -> Vec<Block> {
        self.blocks
    }

    #[cfg(test)]
    pub(crate) fn into_paragraphs(self) -> Vec<Paragraph> {
        self.blocks
            .into_iter()
            .filter_map(|block| match block {
                Block::Paragraph(paragraph) => Some(paragraph),
                Block::Table(_) => None,
                Block::Drawing(_) => None,
            })
            .collect()
    }
}

pub(crate) enum Block {
    Paragraph(Paragraph),
    Table(Table),
    Drawing(super::DrawingParagraph),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordStyleCatalog {
    includes_headings: bool,
}

impl WordStyleCatalog {
    pub(crate) const fn new(includes_headings: bool) -> Self {
        Self { includes_headings }
    }

    pub(crate) const fn includes_headings(self) -> bool {
        self.includes_headings
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BuiltinParagraphStyle {
    Heading(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordOutlineLevel(u8);

impl WordOutlineLevel {
    pub(crate) const fn from_heading_level(level: u8) -> Self {
        Self(level - 1)
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphProperties {
    style: Option<BuiltinParagraphStyle>,
    outline_level: Option<WordOutlineLevel>,
    numbering: Option<NumberingReference>,
    keep_with_next: bool,
    keep_together: bool,
}

impl ParagraphProperties {
    pub(crate) const fn heading(level: u8) -> Self {
        Self {
            style: Some(BuiltinParagraphStyle::Heading(level)),
            outline_level: Some(WordOutlineLevel::from_heading_level(level)),
            numbering: None,
            keep_with_next: true,
            keep_together: true,
        }
    }

    pub(crate) const fn numbered(numbering: NumberingReference) -> Self {
        Self {
            style: None,
            outline_level: None,
            numbering: Some(numbering),
            keep_with_next: false,
            keep_together: false,
        }
    }

    pub(crate) const fn style(self) -> Option<BuiltinParagraphStyle> {
        self.style
    }

    pub(crate) const fn outline_level(self) -> Option<WordOutlineLevel> {
        self.outline_level
    }

    pub(crate) const fn numbering(self) -> Option<NumberingReference> {
        self.numbering
    }

    pub(crate) const fn keeps_with_next(self) -> bool {
        self.keep_with_next
    }

    pub(crate) const fn keeps_together(self) -> bool {
        self.keep_together
    }
}

pub(crate) struct Paragraph {
    runs: Vec<Run>,
    properties: ParagraphProperties,
    origin: SourceSpan,
    syntax: ParagraphSyntaxOrigin,
}

impl Paragraph {
    pub(crate) const fn new(
        runs: Vec<Run>,
        properties: ParagraphProperties,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Self {
        Self {
            runs,
            properties,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<Run>,
        ParagraphProperties,
        SourceSpan,
        ParagraphSyntaxOrigin,
    ) {
        (self.runs, self.properties, self.origin, self.syntax)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Twips(u32);

impl Twips {
    pub(crate) const fn from_rounded(value: u32) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

pub(crate) struct TableGrid {
    columns: Vec<Twips>,
}

impl TableGrid {
    pub(crate) const fn new(columns: Vec<Twips>) -> Self {
        Self { columns }
    }

    pub(crate) fn into_columns(self) -> Vec<Twips> {
        self.columns
    }
}

pub(crate) struct Table {
    width: Twips,
    grid: TableGrid,
    header: Option<TableRow>,
    rows: Vec<TableRow>,
    origin: SourceSpan,
}

impl Table {
    pub(crate) const fn new(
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

    pub(crate) fn into_parts(
        self,
    ) -> (
        Twips,
        TableGrid,
        Option<TableRow>,
        Vec<TableRow>,
        SourceSpan,
    ) {
        (self.width, self.grid, self.header, self.rows, self.origin)
    }
}

pub(crate) struct TableRow {
    cells: Vec<TableCell>,
    origin: SourceSpan,
}

impl TableRow {
    pub(crate) const fn new(cells: Vec<TableCell>, origin: SourceSpan) -> Self {
        Self { cells, origin }
    }

    pub(crate) fn into_parts(self) -> (Vec<TableCell>, SourceSpan) {
        (self.cells, self.origin)
    }
}

pub(crate) struct TableCell {
    width: Twips,
    paragraph: Paragraph,
    origin: SourceSpan,
}

impl TableCell {
    pub(crate) const fn new(width: Twips, paragraph: Paragraph, origin: SourceSpan) -> Self {
        Self {
            width,
            paragraph,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (Twips, Paragraph, SourceSpan) {
        (self.width, self.paragraph, self.origin)
    }
}
