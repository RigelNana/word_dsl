use std::num::NonZeroUsize;

use crate::source::{
    DocumentSyntaxOrigin, HeadingSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan,
};

use super::{
    InlineSequence, Metadata, ParagraphFormat, ParagraphStyleId, StyleCatalog,
    TableOfContentsIntent, TextFragment, Theme,
};

pub(crate) struct Document {
    metadata: Option<Metadata>,
    theme: Option<Theme>,
    styles: StyleCatalog,
    sections: Vec<Section>,
    origin: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

impl Document {
    pub(crate) const fn new(
        metadata: Option<Metadata>,
        theme: Option<Theme>,
        styles: StyleCatalog,
        sections: Vec<Section>,
        origin: SourceSpan,
        syntax: DocumentSyntaxOrigin,
    ) -> Self {
        Self {
            metadata,
            theme,
            styles,
            sections,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<Section>,
        Option<Metadata>,
        Option<Theme>,
        StyleCatalog,
        SourceSpan,
        DocumentSyntaxOrigin,
    ) {
        (
            self.sections,
            self.metadata,
            self.theme,
            self.styles,
            self.origin,
            self.syntax,
        )
    }
}

pub(crate) struct Section {
    blocks: Vec<Block>,
    page: Option<PageSetup>,
    columns: Option<ColumnCount>,
    explicit: bool,
    origin: SourceSpan,
}

impl Section {
    pub(crate) const fn implicit(blocks: Vec<Block>, origin: SourceSpan) -> Self {
        Self {
            blocks,
            page: None,
            columns: None,
            explicit: false,
            origin,
        }
    }

    pub(crate) const fn explicit(
        blocks: Vec<Block>,
        page: Option<PageSetup>,
        columns: Option<ColumnCount>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            blocks,
            page,
            columns,
            explicit: true,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<Block>,
        Option<PageSetup>,
        Option<ColumnCount>,
        bool,
        SourceSpan,
    ) {
        (
            self.blocks,
            self.page,
            self.columns,
            self.explicit,
            self.origin,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PageSizePreset {
    A4,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PageSetup {
    size: PageSizePreset,
    margin: Length,
}

impl PageSetup {
    pub(crate) const fn new(size: PageSizePreset, margin: Length) -> Self {
        Self { size, margin }
    }

    pub(crate) const fn into_parts(self) -> (PageSizePreset, Length) {
        (self.size, self.margin)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ColumnCount(u16);

impl ColumnCount {
    pub(crate) const fn new(value: u16) -> Option<Self> {
        if value > 0 { Some(Self(value)) } else { None }
    }

    pub(crate) const fn value(self) -> u16 {
        self.0
    }
}

pub(crate) enum Block {
    Paragraph(Paragraph),
    Heading(Heading),
    List(ListBlock),
    Table(Table),
    Image(Image),
    TableOfContents(TableOfContentsIntent),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OutlineLevel(u8);

impl OutlineLevel {
    pub(crate) const fn new(value: u8) -> Option<Self> {
        if value >= 1 && value <= 9 {
            Some(Self(value))
        } else {
            None
        }
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ListKind {
    Unordered,
    Ordered,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ListStart(u32);

impl ListStart {
    pub(crate) const ONE: Self = Self(1);

    pub(crate) const fn new(value: u32) -> Option<Self> {
        if value >= 1 && value <= i32::MAX as u32 {
            Some(Self(value))
        } else {
            None
        }
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

pub(crate) struct ListBlock {
    kind: ListKind,
    start: ListStart,
    items: Vec<ListItem>,
    origin: SourceSpan,
    syntax: ListSyntaxOrigin,
}

impl ListBlock {
    pub(crate) const fn new(
        kind: ListKind,
        start: ListStart,
        items: Vec<ListItem>,
        origin: SourceSpan,
        syntax: ListSyntaxOrigin,
    ) -> Self {
        Self {
            kind,
            start,
            items,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        ListKind,
        ListStart,
        Vec<ListItem>,
        SourceSpan,
        ListSyntaxOrigin,
    ) {
        (self.kind, self.start, self.items, self.origin, self.syntax)
    }
}

pub(crate) struct ListItem {
    content: InlineSequence,
    origin: SourceSpan,
}

impl ListItem {
    pub(crate) const fn new(content: InlineSequence, origin: SourceSpan) -> Self {
        Self { content, origin }
    }

    pub(crate) fn into_parts(self) -> (InlineSequence, SourceSpan) {
        (self.content, self.origin)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LengthUnit {
    Points,
    Millimeters,
    Centimeters,
    Inches,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Length {
    numerator: u128,
    denominator: u128,
    unit: LengthUnit,
}

impl Length {
    pub(crate) const fn new(numerator: u128, denominator: u128, unit: LengthUnit) -> Self {
        Self {
            numerator,
            denominator,
            unit,
        }
    }

    pub(crate) const fn into_parts(self) -> (u128, u128, LengthUnit) {
        (self.numerator, self.denominator, self.unit)
    }
}

pub(crate) struct Table {
    columns: Vec<Length>,
    header: Option<TableRow>,
    rows: Vec<TableRow>,
    origin: SourceSpan,
}

impl Table {
    pub(crate) const fn new(
        columns: Vec<Length>,
        header: Option<TableRow>,
        rows: Vec<TableRow>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            columns,
            header,
            rows,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (Vec<Length>, Option<TableRow>, Vec<TableRow>, SourceSpan) {
        (self.columns, self.header, self.rows, self.origin)
    }
}

pub(crate) struct Image {
    source: String,
    source_origin: SourceSpan,
    width: Length,
    height: Length,
    alt_text: TextFragment,
    origin: SourceSpan,
}

impl Image {
    pub(crate) const fn new(
        source: String,
        source_origin: SourceSpan,
        width: Length,
        height: Length,
        alt_text: TextFragment,
        origin: SourceSpan,
    ) -> Self {
        Self {
            source,
            source_origin,
            width,
            height,
            alt_text,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (String, SourceSpan, Length, Length, TextFragment, SourceSpan) {
        (
            self.source,
            self.source_origin,
            self.width,
            self.height,
            self.alt_text,
            self.origin,
        )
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
    content: InlineSequence,
    row_span: NonZeroUsize,
    column_span: NonZeroUsize,
    origin: SourceSpan,
}

impl TableCell {
    pub(crate) const fn new(
        content: InlineSequence,
        row_span: NonZeroUsize,
        column_span: NonZeroUsize,
        origin: SourceSpan,
    ) -> Self {
        Self {
            content,
            row_span,
            column_span,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (InlineSequence, NonZeroUsize, NonZeroUsize, SourceSpan) {
        (self.content, self.row_span, self.column_span, self.origin)
    }
}

pub(crate) struct Heading {
    level: OutlineLevel,
    content: InlineSequence,
    origin: SourceSpan,
    syntax: HeadingSyntaxOrigin,
}

impl Heading {
    pub(crate) const fn new(
        level: OutlineLevel,
        content: InlineSequence,
        origin: SourceSpan,
        syntax: HeadingSyntaxOrigin,
    ) -> Self {
        Self {
            level,
            content,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        OutlineLevel,
        InlineSequence,
        SourceSpan,
        HeadingSyntaxOrigin,
    ) {
        (self.level, self.content, self.origin, self.syntax)
    }
}

pub(crate) struct Paragraph {
    content: InlineSequence,
    style: Option<ParagraphStyleId>,
    format: Option<Box<ParagraphFormat>>,
    origin: SourceSpan,
    syntax: ParagraphSyntaxOrigin,
}

impl Paragraph {
    pub(crate) fn new(
        content: InlineSequence,
        style: Option<ParagraphStyleId>,
        format: ParagraphFormat,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Self {
        let format = (!format.is_empty()).then(|| Box::new(format));
        Self {
            content,
            format,
            style,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        InlineSequence,
        Option<ParagraphStyleId>,
        ParagraphFormat,
        SourceSpan,
        ParagraphSyntaxOrigin,
    ) {
        (
            self.content,
            self.style,
            self.format.map(|format| *format).unwrap_or_default(),
            self.origin,
            self.syntax,
        )
    }
}
