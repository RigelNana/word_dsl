use std::num::NonZeroUsize;

use crate::source::{DocumentSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan};

use super::{
    AssetCatalog, HirAssetId, InlineSequence, Metadata, ParagraphFormat, ParagraphStyleId,
    StyleCatalog, TableOfContentsIntent, Theme,
};

pub(crate) struct Document {
    metadata: Option<Metadata>,
    theme: Option<Theme>,
    styles: StyleCatalog,
    sections: Vec<Section>,
    assets: AssetCatalog,
    origin: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

impl Document {
    pub(crate) const fn new(
        metadata: Option<Metadata>,
        theme: Option<Theme>,
        styles: StyleCatalog,
        sections: Vec<Section>,
        assets: AssetCatalog,
        origin: SourceSpan,
        syntax: DocumentSyntaxOrigin,
    ) -> Self {
        Self {
            metadata,
            theme,
            styles,
            sections,
            assets,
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
        AssetCatalog,
        SourceSpan,
        DocumentSyntaxOrigin,
    ) {
        (
            self.sections,
            self.metadata,
            self.theme,
            self.styles,
            self.assets,
            self.origin,
            self.syntax,
        )
    }
}

pub(crate) struct Section {
    blocks: Vec<Block>,
    page: PageIntent,
    columns: Option<ColumnCount>,
    explicit: bool,
    origin: SourceSpan,
}

impl Section {
    pub(crate) const fn new(
        blocks: Vec<Block>,
        page: PageIntent,
        columns: Option<ColumnCount>,
        explicit: bool,
        origin: SourceSpan,
    ) -> Self {
        Self {
            blocks,
            page,
            columns,
            explicit,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<Block>,
        PageIntent,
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
pub(crate) enum PageIntent {
    ConsumerDefault,
    Preset {
        size: PageSizePreset,
        margins: PageMargins,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PageSizePreset {
    A4,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PageMargins {
    top: Length,
    right: Length,
    bottom: Length,
    left: Length,
}

impl PageMargins {
    pub(crate) const fn uniform(value: Length) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    pub(crate) const fn into_parts(self) -> (Length, Length, Length, Length) {
        (self.top, self.right, self.bottom, self.left)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ColumnCount(u16);

impl ColumnCount {
    pub(crate) const fn from_validated(value: u16) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u16 {
        self.0
    }
}

pub(crate) enum Block {
    Paragraph(Paragraph),
    List(ListBlock),
    Table(Table),
    Figure(Figure),
    TableOfContents(TableOfContentsIntent),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ListKind {
    Unordered,
    Ordered,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ListStart(u32);

impl ListStart {
    pub(crate) const fn from_validated(value: u32) -> Self {
        Self(value)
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
    pub(crate) const fn from_validated(
        numerator: u128,
        denominator: u128,
        unit: LengthUnit,
    ) -> Self {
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

pub(crate) struct Figure {
    asset: HirAssetId,
    width: Length,
    height: Length,
    alt_text: super::TextFragment,
    origin: SourceSpan,
}

impl Figure {
    pub(crate) const fn new(
        asset: HirAssetId,
        width: Length,
        height: Length,
        alt_text: super::TextFragment,
        origin: SourceSpan,
    ) -> Self {
        Self {
            asset,
            width,
            height,
            alt_text,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (HirAssetId, Length, Length, super::TextFragment, SourceSpan) {
        (
            self.asset,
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OutlineLevel(u8);

impl OutlineLevel {
    pub(crate) const fn from_validated(value: u8) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ParagraphRole {
    Body,
    Heading(OutlineLevel),
}

pub(crate) struct Paragraph {
    content: InlineSequence,
    role: ParagraphRole,
    style: Option<ParagraphStyleId>,
    direct: Option<Box<ParagraphFormat>>,
    origin: SourceSpan,
    syntax: ParagraphSyntaxOrigin,
}

impl Paragraph {
    pub(crate) fn new(
        content: InlineSequence,
        role: ParagraphRole,
        style: Option<ParagraphStyleId>,
        direct: ParagraphFormat,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Self {
        let direct = (!direct.is_empty()).then(|| Box::new(direct));
        Self {
            content,
            role,
            direct,
            style,
            origin,
            syntax,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        InlineSequence,
        ParagraphRole,
        Option<ParagraphStyleId>,
        ParagraphFormat,
        SourceSpan,
        ParagraphSyntaxOrigin,
    ) {
        (
            self.content,
            self.role,
            self.style,
            self.direct.map(|direct| *direct).unwrap_or_default(),
            self.origin,
            self.syntax,
        )
    }
}
