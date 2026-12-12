use crate::source::{
    DocumentSyntaxOrigin, HeadingSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan,
};

use super::{
    AutoMathNumber, BibliographyBlock, BlockContentControl, BookmarkCatalog, CaptionBlock,
    CommentCatalog, CoreBookmarkId, DocumentSettings, FontSize, HeaderFooterRegion, InlineSequence,
    Metadata, NoteCatalog, NumberingCatalog, NumberingFormat, NumberingId, ParagraphFormat,
    ParagraphSpacing, ParagraphStyleId, RevisionCatalog, RgbColor, StyleCatalog, Table,
    TableOfContentsIntent, TextFragment, Theme,
};
use crate::math::{MathAlignment, MathExpr};

pub(crate) struct Document {
    metadata: Option<Metadata>,
    settings: Option<DocumentSettings>,
    theme: Option<Theme>,
    styles: StyleCatalog,
    numberings: NumberingCatalog,
    sections: Vec<Section>,
    notes: NoteCatalog,
    bookmarks: BookmarkCatalog,
    comments: CommentCatalog,
    revisions: RevisionCatalog,
    custom_xml: super::CustomXmlCatalog,
    origin: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

pub(crate) struct DocumentParts {
    pub(crate) metadata: Option<Metadata>,
    pub(crate) settings: Option<DocumentSettings>,
    pub(crate) theme: Option<Theme>,
    pub(crate) styles: StyleCatalog,
    pub(crate) numberings: NumberingCatalog,
    pub(crate) sections: Vec<Section>,
    pub(crate) notes: NoteCatalog,
    pub(crate) bookmarks: BookmarkCatalog,
    pub(crate) comments: CommentCatalog,
    pub(crate) revisions: RevisionCatalog,
    pub(crate) custom_xml: super::CustomXmlCatalog,
    pub(crate) origin: SourceSpan,
    pub(crate) syntax: DocumentSyntaxOrigin,
}

impl Document {
    pub(crate) fn new(parts: DocumentParts) -> Self {
        Self {
            metadata: parts.metadata,
            settings: parts.settings,
            theme: parts.theme,
            styles: parts.styles,
            numberings: parts.numberings,
            sections: parts.sections,
            notes: parts.notes,
            bookmarks: parts.bookmarks,
            comments: parts.comments,
            revisions: parts.revisions,
            custom_xml: parts.custom_xml,
            origin: parts.origin,
            syntax: parts.syntax,
        }
    }

    pub(crate) fn into_parts(self) -> DocumentParts {
        DocumentParts {
            metadata: self.metadata,
            settings: self.settings,
            theme: self.theme,
            styles: self.styles,
            numberings: self.numberings,
            sections: self.sections,
            notes: self.notes,
            bookmarks: self.bookmarks,
            comments: self.comments,
            revisions: self.revisions,
            custom_xml: self.custom_xml,
            origin: self.origin,
            syntax: self.syntax,
        }
    }
}

pub(crate) struct Section {
    blocks: Vec<Block>,
    regions: Vec<HeaderFooterRegion>,
    format: SectionFormat,
    explicit: bool,
    origin: SourceSpan,
}

impl Section {
    pub(crate) const fn implicit(blocks: Vec<Block>, origin: SourceSpan) -> Self {
        Self {
            blocks,
            regions: Vec::new(),
            format: SectionFormat::empty(),
            explicit: false,
            origin,
        }
    }

    pub(crate) const fn explicit(
        blocks: Vec<Block>,
        regions: Vec<HeaderFooterRegion>,
        format: SectionFormat,
        origin: SourceSpan,
    ) -> Self {
        Self {
            blocks,
            regions,
            format,
            explicit: true,
            origin,
        }
    }

    pub(crate) fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }

    pub(crate) fn regions_mut(&mut self) -> &mut [HeaderFooterRegion] {
        &mut self.regions
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<Block>,
        Vec<HeaderFooterRegion>,
        SectionFormat,
        bool,
        SourceSpan,
    ) {
        (
            self.blocks,
            self.regions,
            self.format,
            self.explicit,
            self.origin,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct SectionFormat {
    page: Option<PageSetup>,
    columns: Option<ColumnLayout>,
    line_numbering: Option<LineNumbering>,
    break_type: Option<SectionBreakType>,
    page_numbering: Option<PageNumbering>,
    doc_grid: Option<DocumentGrid>,
    different_first_page: Option<bool>,
}

impl SectionFormat {
    pub(crate) const fn empty() -> Self {
        Self {
            page: None,
            columns: None,
            line_numbering: None,
            break_type: None,
            page_numbering: None,
            doc_grid: None,
            different_first_page: None,
        }
    }

    pub(crate) const fn new(
        page: Option<PageSetup>,
        columns: Option<ColumnLayout>,
        line_numbering: Option<LineNumbering>,
        break_type: Option<SectionBreakType>,
        page_numbering: Option<PageNumbering>,
        doc_grid: Option<DocumentGrid>,
        different_first_page: Option<bool>,
    ) -> Self {
        Self {
            page,
            columns,
            line_numbering,
            break_type,
            page_numbering,
            doc_grid,
            different_first_page,
        }
    }

    #[allow(clippy::type_complexity)]
    pub(crate) const fn into_parts(
        self,
    ) -> (
        Option<PageSetup>,
        Option<ColumnLayout>,
        Option<LineNumbering>,
        Option<SectionBreakType>,
        Option<PageNumbering>,
        Option<DocumentGrid>,
        Option<bool>,
    ) {
        (
            self.page,
            self.columns,
            self.line_numbering,
            self.break_type,
            self.page_numbering,
            self.doc_grid,
            self.different_first_page,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DocumentGridType {
    Default,
    Lines,
    LinesAndChars,
    SnapToChars,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DocumentGrid {
    grid_type: Option<DocumentGridType>,
    line_pitch: Option<Length>,
    char_space: Option<i32>,
}

impl DocumentGrid {
    pub(crate) const fn new(
        grid_type: Option<DocumentGridType>,
        line_pitch: Option<Length>,
        char_space: Option<i32>,
    ) -> Self {
        Self {
            grid_type,
            line_pitch,
            char_space,
        }
    }

    pub(crate) const fn into_parts(
        self,
    ) -> (Option<DocumentGridType>, Option<Length>, Option<i32>) {
        (self.grid_type, self.line_pitch, self.char_space)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SectionBreakType {
    NextPage,
    Continuous,
    EvenPage,
    OddPage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PageNumberFormat {
    Decimal,
    UpperRoman,
    LowerRoman,
    UpperLetter,
    LowerLetter,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PageNumberStart(u16);

impl PageNumberStart {
    pub(crate) const fn new(value: u16) -> Option<Self> {
        if value <= 32767 {
            Some(Self(value))
        } else {
            None
        }
    }

    pub(crate) const fn value(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PageNumbering {
    format: Option<PageNumberFormat>,
    start: Option<PageNumberStart>,
}

impl PageNumbering {
    pub(crate) const fn new(
        format: Option<PageNumberFormat>,
        start: Option<PageNumberStart>,
    ) -> Self {
        Self { format, start }
    }

    pub(crate) const fn into_parts(self) -> (Option<PageNumberFormat>, Option<PageNumberStart>) {
        (self.format, self.start)
    }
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
    pub(crate) const fn uniform(value: Length) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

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
pub(crate) enum LineNumberRestart {
    Continuous,
    Page,
    Section,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LineNumberCountBy(u16);

impl LineNumberCountBy {
    pub(crate) const fn new(value: u16) -> Option<Self> {
        if value >= 1 && value <= 100 {
            Some(Self(value))
        } else {
            None
        }
    }

    pub(crate) const fn value(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LineNumberStart(u16);

impl LineNumberStart {
    pub(crate) const fn new(value: u16) -> Option<Self> {
        if value <= 32767 {
            Some(Self(value))
        } else {
            None
        }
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
    pub(crate) const fn new(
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
    pub(crate) const fn new(value: u16) -> Option<Self> {
        if value >= 1 && value <= 45 {
            Some(Self(value))
        } else {
            None
        }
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
    pub(crate) const fn count_only(count: ColumnCount) -> Self {
        Self {
            count,
            spacing: None,
            separator: None,
        }
    }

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
    Heading(Heading),
    List(ListBlock),
    Table(Table),
    Image(Image),
    Textbox(Textbox),
    Math(MathBlock),
    TableOfContents(TableOfContentsIntent),
    Caption(CaptionBlock),
    Bibliography(BibliographyBlock),
    Break {
        kind: BlockBreakKind,
        origin: SourceSpan,
    },
    ContentControl(BlockContentControl),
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ListConfig {
    Builtin {
        kind: ListKind,
        format: Option<NumberingFormat>,
        text: Option<String>,
        start: ListStart,
    },
    Named {
        definition: NumberingId,
        start: Option<ListStart>,
    },
    Inherit {
        start: Option<ListStart>,
    },
    ContinueFrom {
        target: String,
        target_origin: SourceSpan,
    },
}

pub(crate) struct ListBlock {
    config: ListConfig,
    id: Option<(String, SourceSpan)>,
    entries: Vec<ListEntry>,
    origin: SourceSpan,
    syntax: ListSyntaxOrigin,
}

impl ListBlock {
    pub(crate) const fn new(
        config: ListConfig,
        id: Option<(String, SourceSpan)>,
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

    pub(crate) fn entries_mut(&mut self) -> &mut [ListEntry] {
        &mut self.entries
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        ListConfig,
        Option<(String, SourceSpan)>,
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

    pub(crate) fn body_mut(&mut self) -> &mut ListItemBody {
        &mut self.body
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ImageSizeSpec {
    Exact { width: Length, height: Length },
    FitWidth(Length),
    FitHeight(Length),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ImageAlignment {
    Left,
    Center,
    Right,
}

pub(crate) struct Image {
    source: String,
    source_origin: SourceSpan,
    size: ImageSizeSpec,
    alt_text: TextFragment,
    alignment: Option<ImageAlignment>,
    keep_with_next: Option<bool>,
    origin: SourceSpan,
}

impl Image {
    pub(crate) const fn new(
        source: String,
        source_origin: SourceSpan,
        size: ImageSizeSpec,
        alt_text: TextFragment,
        alignment: Option<ImageAlignment>,
        keep_with_next: Option<bool>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            source,
            source_origin,
            size,
            alt_text,
            alignment,
            keep_with_next,
            origin,
        }
    }

    #[allow(clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
        String,
        SourceSpan,
        ImageSizeSpec,
        TextFragment,
        Option<ImageAlignment>,
        Option<bool>,
        SourceSpan,
    ) {
        (
            self.source,
            self.source_origin,
            self.size,
            self.alt_text,
            self.alignment,
            self.keep_with_next,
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
    pub(crate) const fn new(negative: bool, length: Length) -> Self {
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
pub(crate) enum TextboxTextDirection {
    Horizontal,
    VerticalRotated,
    Vertical,
    BottomToTop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TextboxVerticalAlignment {
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TextboxFill {
    None,
    Solid(RgbColor),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TextboxBorder {
    None,
    Solid { color: RgbColor, width: Length },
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
    text_direction: Option<TextboxTextDirection>,
    vertical_alignment: Option<TextboxVerticalAlignment>,
    fill: TextboxFill,
    border: TextboxBorder,
    z_index: u32,
    allow_overlap: bool,
    lock_anchor: bool,
    lock_position: bool,
    lock_size: bool,
    visible: bool,
    name: Option<String>,
    blocks: Vec<Block>,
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
        text_direction: Option<TextboxTextDirection>,
        vertical_alignment: Option<TextboxVerticalAlignment>,
        fill: TextboxFill,
        border: TextboxBorder,
        z_index: u32,
        allow_overlap: bool,
        lock_anchor: bool,
        lock_position: bool,
        lock_size: bool,
        visible: bool,
        name: Option<String>,
        blocks: Vec<Block>,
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
            text_direction,
            vertical_alignment,
            fill,
            border,
            z_index,
            allow_overlap,
            lock_anchor,
            lock_position,
            lock_size,
            visible,
            name,
            blocks,
            origin,
        }
    }

    pub(crate) fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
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
        Option<TextboxTextDirection>,
        Option<TextboxVerticalAlignment>,
        TextboxFill,
        TextboxBorder,
        u32,
        bool,
        bool,
        bool,
        bool,
        bool,
        Option<String>,
        Vec<Block>,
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
            self.text_direction,
            self.vertical_alignment,
            self.fill,
            self.border,
            self.z_index,
            self.allow_overlap,
            self.lock_anchor,
            self.lock_position,
            self.lock_size,
            self.visible,
            self.name,
            self.blocks,
            self.origin,
        )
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

    pub(crate) const fn level(&self) -> OutlineLevel {
        self.level
    }

    pub(crate) fn content_mut(&mut self) -> &mut InlineSequence {
        &mut self.content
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

    pub(crate) fn content_mut(&mut self) -> &mut InlineSequence {
        &mut self.content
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

pub(crate) enum MathNumber {
    None,
    Literal(TextFragment),
    Auto(AutoMathNumber),
    Sequence(InlineSequence),
}

pub(crate) struct MathBlock {
    expression: MathExpr,
    alignment: MathAlignment,
    number: MathNumber,
    label: Option<CoreBookmarkId>,
    style: Option<ParagraphStyleId>,
    spacing: ParagraphSpacing,
    font_size: Option<FontSize>,
    color: Option<RgbColor>,
    origin: SourceSpan,
}

impl MathBlock {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        expression: MathExpr,
        alignment: MathAlignment,
        number: MathNumber,
        label: Option<CoreBookmarkId>,
        style: Option<ParagraphStyleId>,
        spacing: ParagraphSpacing,
        font_size: Option<FontSize>,
        color: Option<RgbColor>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            expression,
            alignment,
            number,
            label,
            style,
            spacing,
            font_size,
            color,
            origin,
        }
    }

    pub(crate) const fn label(&self) -> Option<CoreBookmarkId> {
        self.label
    }

    pub(crate) const fn style(&self) -> Option<ParagraphStyleId> {
        self.style
    }

    pub(crate) const fn set_style(&mut self, style: ParagraphStyleId) {
        self.style = Some(style);
    }

    pub(crate) const fn number(&self) -> &MathNumber {
        &self.number
    }

    pub(crate) const fn origin(&self) -> SourceSpan {
        self.origin
    }

    pub(crate) fn number_mut(&mut self) -> &mut MathNumber {
        &mut self.number
    }

    #[allow(clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
        MathExpr,
        MathAlignment,
        MathNumber,
        Option<CoreBookmarkId>,
        Option<ParagraphStyleId>,
        ParagraphSpacing,
        Option<FontSize>,
        Option<RgbColor>,
        SourceSpan,
    ) {
        (
            self.expression,
            self.alignment,
            self.number,
            self.label,
            self.style,
            self.spacing,
            self.font_size,
            self.color,
            self.origin,
        )
    }
}
