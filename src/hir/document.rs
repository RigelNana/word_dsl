use crate::source::{DocumentSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan};

use super::{
    AssetCatalog, BlockContentControl, CommentCatalog, CustomXmlCatalog, FlowArena,
    HeaderFooterBinding, HirAssetId, HirFlowId, HirListId, HirNumberingId, InlineSequence,
    Metadata, NoteCatalog, NumberingCatalog, NumberingFormat, ParagraphFormat, ParagraphStyleId,
    RegionCatalog, RevisionCatalog, StyleCatalog, SymbolCatalog, Table, TableOfContentsIntent,
    Theme,
};

pub(crate) struct Document {
    metadata: Option<Metadata>,
    theme: Option<Theme>,
    styles: StyleCatalog,
    numberings: NumberingCatalog,
    sections: Vec<Section>,
    flows: FlowArena,
    regions: RegionCatalog,
    assets: AssetCatalog,
    notes: NoteCatalog,
    symbols: SymbolCatalog,
    comments: CommentCatalog,
    revisions: RevisionCatalog,
    custom_xml: CustomXmlCatalog,
    origin: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

pub(crate) struct DocumentParts {
    pub(crate) sections: Vec<Section>,
    pub(crate) metadata: Option<Metadata>,
    pub(crate) theme: Option<Theme>,
    pub(crate) styles: StyleCatalog,
    pub(crate) numberings: NumberingCatalog,
    pub(crate) flows: FlowArena,
    pub(crate) regions: RegionCatalog,
    pub(crate) assets: AssetCatalog,
    pub(crate) notes: NoteCatalog,
    pub(crate) symbols: SymbolCatalog,
    pub(crate) comments: CommentCatalog,
    pub(crate) revisions: RevisionCatalog,
    pub(crate) custom_xml: CustomXmlCatalog,
    pub(crate) origin: SourceSpan,
    pub(crate) syntax: DocumentSyntaxOrigin,
}

impl Document {
    pub(crate) fn new(parts: DocumentParts) -> Self {
        Self {
            metadata: parts.metadata,
            theme: parts.theme,
            styles: parts.styles,
            numberings: parts.numberings,
            sections: parts.sections,
            flows: parts.flows,
            regions: parts.regions,
            assets: parts.assets,
            notes: parts.notes,
            symbols: parts.symbols,
            origin: parts.origin,
            comments: parts.comments,
            revisions: parts.revisions,
            custom_xml: parts.custom_xml,
            syntax: parts.syntax,
        }
    }

    pub(crate) fn into_parts(self) -> DocumentParts {
        DocumentParts {
            sections: self.sections,
            metadata: self.metadata,
            theme: self.theme,
            styles: self.styles,
            numberings: self.numberings,
            flows: self.flows,
            regions: self.regions,
            assets: self.assets,
            notes: self.notes,
            symbols: self.symbols,
            origin: self.origin,
            comments: self.comments,
            revisions: self.revisions,
            custom_xml: self.custom_xml,
            syntax: self.syntax,
        }
    }
}

pub(crate) struct Section {
    content: HirFlowId,
    format: SectionFormat,
    header_footer: HeaderFooterBinding,
    explicit: bool,
    origin: SourceSpan,
}

impl Section {
    pub(crate) const fn new(
        content: HirFlowId,
        format: SectionFormat,
        header_footer: HeaderFooterBinding,
        explicit: bool,
        origin: SourceSpan,
    ) -> Self {
        Self {
            content,
            format,
            header_footer,
            explicit,
            origin,
        }
    }

    pub(crate) const fn into_parts(
        self,
    ) -> (
        HirFlowId,
        SectionFormat,
        HeaderFooterBinding,
        bool,
        SourceSpan,
    ) {
        (
            self.content,
            self.format,
            self.header_footer,
            self.explicit,
            self.origin,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SectionFormat {
    page: PageIntent,
    columns: Option<ColumnLayout>,
    line_numbering: Option<LineNumbering>,
}

impl SectionFormat {
    pub(crate) const fn new(
        page: PageIntent,
        columns: Option<ColumnLayout>,
        line_numbering: Option<LineNumbering>,
    ) -> Self {
        Self {
            page,
            columns,
            line_numbering,
        }
    }

    pub(crate) const fn into_parts(
        self,
    ) -> (PageIntent, Option<ColumnLayout>, Option<LineNumbering>) {
        (self.page, self.columns, self.line_numbering)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LineNumberRestart {
    Continuous,
    Page,
    Section,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LineNumberCountBy(u16);

impl LineNumberCountBy {
    pub(crate) const fn from_validated(value: u16) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LineNumberStart(u16);

impl LineNumberStart {
    pub(crate) const fn from_validated(value: u16) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LineNumbering {
    count_by: LineNumberCountBy,
    start: LineNumberStart,
    restart: LineNumberRestart,
    distance: Option<Length>,
}

impl LineNumbering {
    pub(crate) const fn from_validated(
        count_by: LineNumberCountBy,
        start: LineNumberStart,
        restart: LineNumberRestart,
        distance: Option<Length>,
    ) -> Self {
        Self {
            count_by,
            start,
            restart,
            distance,
        }
    }

    pub(crate) const fn into_parts(
        self,
    ) -> (
        LineNumberCountBy,
        LineNumberStart,
        LineNumberRestart,
        Option<Length>,
    ) {
        (self.count_by, self.start, self.restart, self.distance)
    }
}

// Sections are few and page setup is moved once; boxing would add one allocation per explicit page.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PageIntent {
    ConsumerDefault,
    Explicit(PageSetup),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PageSizePreset {
    A3,
    A4,
    A5,
    Letter,
    Legal,
    Tabloid,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PageSize {
    Preset(PageSizePreset),
    Custom { width: Length, height: Length },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PageOrientation {
    Portrait,
    Landscape,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PageMargins {
    top: Length,
    right: Length,
    bottom: Length,
    left: Length,
}

impl PageMargins {
    pub(crate) const fn new(top: Length, right: Length, bottom: Length, left: Length) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub(crate) const fn into_parts(self) -> (Length, Length, Length, Length) {
        (self.top, self.right, self.bottom, self.left)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PageSetup {
    size: PageSize,
    orientation: Option<PageOrientation>,
    margins: PageMargins,
    header_distance: Length,
    footer_distance: Length,
    gutter: Length,
    mirror_margins: Option<bool>,
}

pub(crate) struct PageSetupParts {
    pub(crate) size: PageSize,
    pub(crate) orientation: Option<PageOrientation>,
    pub(crate) margins: PageMargins,
    pub(crate) header_distance: Length,
    pub(crate) footer_distance: Length,
    pub(crate) gutter: Length,
    pub(crate) mirror_margins: Option<bool>,
}

impl PageSetup {
    pub(crate) const fn new(
        size: PageSize,
        orientation: Option<PageOrientation>,
        margins: PageMargins,
        header_distance: Length,
        footer_distance: Length,
        gutter: Length,
        mirror_margins: Option<bool>,
    ) -> Self {
        Self {
            size,
            orientation,
            margins,
            header_distance,
            footer_distance,
            gutter,
            mirror_margins,
        }
    }

    pub(crate) const fn into_parts(self) -> PageSetupParts {
        PageSetupParts {
            size: self.size,
            orientation: self.orientation,
            margins: self.margins,
            header_distance: self.header_distance,
            footer_distance: self.footer_distance,
            gutter: self.gutter,
            mirror_margins: self.mirror_margins,
        }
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ColumnLayout {
    count: ColumnCount,
    spacing: Option<Length>,
    separator: Option<bool>,
}

impl ColumnLayout {
    pub(crate) const fn new(
        count: ColumnCount,
        spacing: Option<Length>,
        separator: Option<bool>,
    ) -> Self {
        Self {
            count,
            spacing,
            separator,
        }
    }

    pub(crate) const fn into_parts(self) -> (ColumnCount, Option<Length>, Option<bool>) {
        (self.count, self.spacing, self.separator)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BlockBreakKind {
    Page,
    Column,
}

#[allow(clippy::large_enum_variant)]
pub(crate) enum Block {
    Paragraph(Paragraph),
    List(ListBlock),
    Table(Table),
    Figure(Figure),
    Textbox(Textbox),
    TableOfContents(TableOfContentsIntent),
    Break {
        kind: BlockBreakKind,
        origin: SourceSpan,
    },
    ContentControl(BlockContentControl),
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ListConfig {
    Builtin {
        kind: ListKind,
        format: Option<NumberingFormat>,
        text: Option<String>,
        start: ListStart,
    },
    Named {
        definition: HirNumberingId,
        start: Option<ListStart>,
    },
    Inherit {
        start: Option<ListStart>,
    },
    ContinueFrom {
        target: HirListId,
    },
}

pub(crate) struct ListBlock {
    config: ListConfig,
    id: Option<HirListId>,
    entries: Vec<ListEntry>,
    origin: SourceSpan,
    syntax: ListSyntaxOrigin,
}

impl ListBlock {
    pub(crate) const fn new(
        config: ListConfig,
        id: Option<HirListId>,
        entries: Vec<ListEntry>,
        origin: SourceSpan,
        syntax: ListSyntaxOrigin,
    ) -> Self {
        Self {
            config,
            id,
            entries,
            origin,
            syntax,
        }
    }

    pub(crate) fn has_nested_list(&self) -> bool {
        self.entries.iter().any(ListEntry::has_nested_list)
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        ListConfig,
        Option<HirListId>,
        Vec<ListEntry>,
        SourceSpan,
        ListSyntaxOrigin,
    ) {
        (self.config, self.id, self.entries, self.origin, self.syntax)
    }
}

pub(crate) enum ListEntry {
    Item(ListItem),
    SubList(ListBlock),
}

impl ListEntry {
    fn has_nested_list(&self) -> bool {
        match self {
            Self::SubList(_) => true,
            Self::Item(item) => item.has_nested_list(),
        }
    }
}

pub(crate) enum ListItemBody {
    Inline(InlineSequence),
    Blocks(Vec<Block>),
}

pub(crate) struct ListItem {
    body: ListItemBody,
    origin: SourceSpan,
}

impl ListItem {
    pub(crate) const fn inline(content: InlineSequence, origin: SourceSpan) -> Self {
        Self {
            body: ListItemBody::Inline(content),
            origin,
        }
    }

    pub(crate) const fn blocks(blocks: Vec<Block>, origin: SourceSpan) -> Self {
        Self {
            body: ListItemBody::Blocks(blocks),
            origin,
        }
    }

    fn has_nested_list(&self) -> bool {
        match &self.body {
            ListItemBody::Inline(_) => false,
            ListItemBody::Blocks(blocks) => {
                blocks.iter().any(|block| matches!(block, Block::List(_)))
            }
        }
    }

    pub(crate) fn into_parts(self) -> (ListItemBody, SourceSpan) {
        (self.body, self.origin)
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

/// A signed absolute length: a negative flag plus a positive magnitude.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SignedLength {
    negative: bool,
    length: Length,
}

impl SignedLength {
    pub(crate) const fn from_validated(negative: bool, length: Length) -> Self {
        Self { negative, length }
    }

    pub(crate) const fn into_parts(self) -> (bool, Length) {
        (self.negative, self.length)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TextboxHorizontalRelativeTo {
    Page,
    Margin,
    Column,
    Character,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TextboxVerticalRelativeTo {
    Page,
    Margin,
    Paragraph,
    Line,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TextboxWrap {
    None,
    Square,
    Tight,
    Through,
    TopAndBottom,
    BehindText,
    InFrontOfText,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TextboxMargins {
    top: Length,
    right: Length,
    bottom: Length,
    left: Length,
}

impl TextboxMargins {
    pub(crate) const fn from_validated(
        top: Length,
        right: Length,
        bottom: Length,
        left: Length,
    ) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub(crate) const fn into_parts(self) -> (Length, Length, Length, Length) {
        (self.top, self.right, self.bottom, self.left)
    }
}

pub(crate) struct Textbox {
    width: Length,
    height: Length,
    x: SignedLength,
    y: SignedLength,
    horizontal_relative_to: TextboxHorizontalRelativeTo,
    vertical_relative_to: TextboxVerticalRelativeTo,
    wrap: TextboxWrap,
    margins: Option<TextboxMargins>,
    wrap_margins: TextboxMargins,
    z_index: u32,
    allow_overlap: bool,
    lock_anchor: bool,
    lock_position: bool,
    lock_size: bool,
    visible: bool,
    name: Option<String>,
    content: HirFlowId,
    origin: SourceSpan,
}

impl Textbox {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        width: Length,
        height: Length,
        x: SignedLength,
        y: SignedLength,
        horizontal_relative_to: TextboxHorizontalRelativeTo,
        vertical_relative_to: TextboxVerticalRelativeTo,
        wrap: TextboxWrap,
        margins: Option<TextboxMargins>,
        wrap_margins: TextboxMargins,
        z_index: u32,
        allow_overlap: bool,
        lock_anchor: bool,
        lock_position: bool,
        lock_size: bool,
        visible: bool,
        name: Option<String>,
        content: HirFlowId,
        origin: SourceSpan,
    ) -> Self {
        Self {
            width,
            height,
            x,
            y,
            horizontal_relative_to,
            vertical_relative_to,
            wrap,
            margins,
            wrap_margins,
            z_index,
            allow_overlap,
            lock_anchor,
            lock_position,
            lock_size,
            visible,
            name,
            content,
            origin,
        }
    }

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
        Length,
        Length,
        SignedLength,
        SignedLength,
        TextboxHorizontalRelativeTo,
        TextboxVerticalRelativeTo,
        TextboxWrap,
        Option<TextboxMargins>,
        TextboxMargins,
        u32,
        bool,
        bool,
        bool,
        bool,
        bool,
        Option<String>,
        HirFlowId,
        SourceSpan,
    ) {
        (
            self.width,
            self.height,
            self.x,
            self.y,
            self.horizontal_relative_to,
            self.vertical_relative_to,
            self.wrap,
            self.margins,
            self.wrap_margins,
            self.z_index,
            self.allow_overlap,
            self.lock_anchor,
            self.lock_position,
            self.lock_size,
            self.visible,
            self.name,
            self.content,
            self.origin,
        )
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
