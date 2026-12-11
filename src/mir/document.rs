use crate::source::{DocumentSyntaxOrigin, ParagraphSyntaxOrigin, SourceSpan};

use super::{
    BookmarkCatalog, CommentCatalog, CorePropertiesPlan, HeaderFooterReferences, NoteCatalog,
    NumberingCatalog, NumberingReference, ParagraphStyleReference, RangeEvent, RevisionCatalog,
    Run, StoryArena, StoryId, Table, WordCustomXmlStoreCatalog, WordParagraphFormat,
    WordStyleCatalog,
};

pub(crate) struct Document {
    core_properties: Option<CorePropertiesPlan>,
    sections: Vec<Section>,
    stories: StoryArena,
    styles: WordStyleCatalog,
    numbering: NumberingCatalog,
    images: super::ImageResourceCatalog,
    notes: NoteCatalog,
    bookmarks: BookmarkCatalog,
    comments: CommentCatalog,
    revisions: RevisionCatalog,
    custom_xml: WordCustomXmlStoreCatalog,
    origin: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

pub(crate) struct DocumentParts {
    pub(crate) sections: Vec<Section>,
    pub(crate) stories: StoryArena,
    pub(crate) core_properties: Option<CorePropertiesPlan>,
    pub(crate) styles: WordStyleCatalog,
    pub(crate) numbering: NumberingCatalog,
    pub(crate) images: super::ImageResourceCatalog,
    pub(crate) notes: NoteCatalog,
    pub(crate) bookmarks: BookmarkCatalog,
    pub(crate) comments: CommentCatalog,
    pub(crate) revisions: RevisionCatalog,
    pub(crate) custom_xml: WordCustomXmlStoreCatalog,
    pub(crate) origin: SourceSpan,
    pub(crate) syntax: DocumentSyntaxOrigin,
}

impl Document {
    pub(crate) fn new(parts: DocumentParts) -> Self {
        Self {
            core_properties: parts.core_properties,
            sections: parts.sections,
            stories: parts.stories,
            styles: parts.styles,
            numbering: parts.numbering,
            images: parts.images,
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
            sections: self.sections,
            stories: self.stories,
            core_properties: self.core_properties,
            styles: self.styles,
            numbering: self.numbering,
            images: self.images,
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
    story: StoryId,
    block_count: usize,
    properties: Option<SectionPropertiesPlan>,
    header_footer: HeaderFooterReferences,
    origin: SourceSpan,
}

impl Section {
    pub(crate) const fn new(
        story: StoryId,
        block_count: usize,
        properties: Option<SectionPropertiesPlan>,
        header_footer: HeaderFooterReferences,
        origin: SourceSpan,
    ) -> Self {
        Self {
            story,
            block_count,
            properties,
            header_footer,
            origin,
        }
    }

    pub(crate) const fn into_parts(
        self,
    ) -> (
        StoryId,
        usize,
        Option<SectionPropertiesPlan>,
        HeaderFooterReferences,
        SourceSpan,
    ) {
        (
            self.story,
            self.block_count,
            self.properties,
            self.header_footer,
            self.origin,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SectionPropertiesPlan {
    page: Option<WordPagePlan>,
    columns: Option<WordColumnPlan>,
    line_numbering: Option<WordLineNumberingPlan>,
    break_to_next: SectionBreakKind,
}

impl SectionPropertiesPlan {
    pub(crate) const fn new(
        page: Option<WordPagePlan>,
        columns: Option<WordColumnPlan>,
        line_numbering: Option<WordLineNumberingPlan>,
        break_to_next: SectionBreakKind,
    ) -> Self {
        Self {
            page,
            columns,
            line_numbering,
            break_to_next,
        }
    }

    pub(crate) const fn into_parts(
        self,
    ) -> (
        Option<WordPagePlan>,
        Option<WordColumnPlan>,
        Option<WordLineNumberingPlan>,
        SectionBreakKind,
    ) {
        (
            self.page,
            self.columns,
            self.line_numbering,
            self.break_to_next,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordLineNumberRestart {
    Continuous,
    Page,
    Section,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordLineNumberCountBy(u16);

impl WordLineNumberCountBy {
    pub(crate) const fn from_validated(value: u16) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordLineNumberStart(u16);

impl WordLineNumberStart {
    pub(crate) const fn from_validated(value: u16) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordLineNumberingPlan {
    count_by: WordLineNumberCountBy,
    start: WordLineNumberStart,
    restart: WordLineNumberRestart,
    distance: Option<Twips>,
}

impl WordLineNumberingPlan {
    pub(crate) const fn new(
        count_by: WordLineNumberCountBy,
        start: WordLineNumberStart,
        restart: WordLineNumberRestart,
        distance: Option<Twips>,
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
        WordLineNumberCountBy,
        WordLineNumberStart,
        WordLineNumberRestart,
        Option<Twips>,
    ) {
        (self.count_by, self.start, self.restart, self.distance)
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
    mirror_margins: Option<bool>,
}

impl WordPagePlan {
    pub(crate) const fn new(
        size: WordPageSize,
        margins: WordPageMargins,
        mirror_margins: Option<bool>,
    ) -> Self {
        Self {
            size,
            margins,
            mirror_margins,
        }
    }

    pub(crate) const fn into_parts(self) -> (WordPageSize, WordPageMargins, Option<bool>) {
        (self.size, self.margins, self.mirror_margins)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordPageOrientation {
    Portrait,
    Landscape,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordPageSize {
    width: Twips,
    height: Twips,
    orientation: Option<WordPageOrientation>,
}

impl WordPageSize {
    pub(crate) const fn new(
        width: Twips,
        height: Twips,
        orientation: Option<WordPageOrientation>,
    ) -> Self {
        Self {
            width,
            height,
            orientation,
        }
    }

    pub(crate) const fn into_parts(self) -> (Twips, Twips, Option<WordPageOrientation>) {
        (self.width, self.height, self.orientation)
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
    pub(crate) const fn new(
        top: Twips,
        right: Twips,
        bottom: Twips,
        left: Twips,
        header: Twips,
        footer: Twips,
        gutter: Twips,
    ) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
            header,
            footer,
            gutter,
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
pub(crate) struct WordColumnPlan {
    count: u16,
    spacing: Option<Twips>,
    separator: Option<bool>,
}

impl WordColumnPlan {
    pub(crate) const fn from_validated(
        count: u16,
        spacing: Option<Twips>,
        separator: Option<bool>,
    ) -> Self {
        Self {
            count,
            spacing,
            separator,
        }
    }

    pub(crate) const fn into_parts(self) -> (u16, Option<Twips>, Option<bool>) {
        (self.count, self.spacing, self.separator)
    }
}

#[allow(clippy::large_enum_variant)]
pub(crate) enum Block {
    Paragraph(Paragraph),
    Table(Table),
    Drawing(super::DrawingParagraph),
    Textbox(super::Textbox),
    ContentControl(super::WordContentControl),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordOutlineLevel(u8);

impl WordOutlineLevel {
    pub(crate) const fn from_heading_level(level: u8) -> Self {
        Self(level - 1)
    }

    pub(crate) const fn from_validated(value: u8) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphProperties {
    style: Option<ParagraphStyleReference>,
    outline_level: Option<WordOutlineLevel>,
    numbering: Option<NumberingReference>,
    direct: WordParagraphFormat,
}

impl ParagraphProperties {
    pub(crate) const fn heading(level: u8) -> Self {
        Self {
            style: Some(ParagraphStyleReference::Builtin(
                super::BuiltinParagraphStyle::Heading(level),
            )),
            outline_level: Some(WordOutlineLevel::from_heading_level(level)),
            numbering: None,
            direct: WordParagraphFormat::heading(),
        }
    }

    pub(crate) const fn numbered(numbering: NumberingReference) -> Self {
        Self {
            style: None,
            outline_level: None,
            numbering: Some(numbering),
            direct: WordParagraphFormat::empty(),
        }
    }

    pub(crate) const fn custom_style(style: super::WordParagraphStyleId) -> Self {
        Self {
            style: Some(ParagraphStyleReference::Custom(style)),
            outline_level: None,
            numbering: None,
            direct: WordParagraphFormat::empty(),
        }
    }

    pub(crate) fn with_direct(mut self, direct: WordParagraphFormat) -> Self {
        self.direct = direct;
        self
    }

    pub(crate) const fn set_numbering(&mut self, numbering: NumberingReference) {
        self.numbering = Some(numbering);
    }

    pub(crate) fn set_default_start_indent(&mut self, start: Twips) {
        self.direct.set_default_start_indent(start);
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Option<ParagraphStyleReference>,
        Option<WordOutlineLevel>,
        Option<NumberingReference>,
        WordParagraphFormat,
    ) {
        (self.style, self.outline_level, self.numbering, self.direct)
    }
}

pub(crate) struct Paragraph {
    runs: Vec<Run>,
    range_events: Vec<RangeEvent>,
    properties: ParagraphProperties,
    origin: SourceSpan,
    syntax: ParagraphSyntaxOrigin,
}

impl Paragraph {
    pub(crate) const fn new(
        runs: Vec<Run>,
        range_events: Vec<RangeEvent>,
        properties: ParagraphProperties,
        origin: SourceSpan,
        syntax: ParagraphSyntaxOrigin,
    ) -> Self {
        Self {
            runs,
            range_events,
            properties,
            origin,
            syntax,
        }
    }

    pub(crate) const fn set_numbering(&mut self, numbering: NumberingReference) {
        self.properties.set_numbering(numbering);
    }

    pub(crate) fn set_default_start_indent(&mut self, start: Twips) {
        self.properties.set_default_start_indent(start);
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<Run>,
        Vec<RangeEvent>,
        ParagraphProperties,
        SourceSpan,
        ParagraphSyntaxOrigin,
    ) {
        (
            self.runs,
            self.range_events,
            self.properties,
            self.origin,
            self.syntax,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct Twips(u32);

impl Twips {
    pub(crate) const fn from_rounded(value: u32) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}
