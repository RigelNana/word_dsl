use super::{HeaderFooterReference, Twips};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SectionProperties {
    headers: [Option<HeaderFooterReference>; 3],
    footers: [Option<HeaderFooterReference>; 3],
    page: Option<PageProperties>,
    columns: Option<SectionColumns>,
    line_numbering: Option<LineNumbering>,
    break_kind: Option<SectionBreakKind>,
    title_page: bool,
}

impl SectionProperties {
    pub(crate) const fn new(
        headers: [Option<HeaderFooterReference>; 3],
        footers: [Option<HeaderFooterReference>; 3],
        page: Option<PageProperties>,
        columns: Option<SectionColumns>,
        line_numbering: Option<LineNumbering>,
        break_kind: Option<SectionBreakKind>,
        title_page: bool,
    ) -> Self {
        Self {
            headers,
            footers,
            page,
            columns,
            line_numbering,
            break_kind,
            title_page,
        }
    }
    pub(crate) const fn headers(&self) -> &[Option<HeaderFooterReference>; 3] {
        &self.headers
    }

    pub(crate) const fn footers(&self) -> &[Option<HeaderFooterReference>; 3] {
        &self.footers
    }

    pub(crate) const fn page(self) -> Option<PageProperties> {
        self.page
    }

    pub(crate) const fn columns(self) -> Option<SectionColumns> {
        self.columns
    }

    pub(crate) const fn line_numbering(self) -> Option<LineNumbering> {
        self.line_numbering
    }

    pub(crate) const fn break_kind(self) -> Option<SectionBreakKind> {
        self.break_kind
    }

    pub(crate) const fn title_page(self) -> bool {
        self.title_page
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LineNumberRestart {
    Continuous,
    Page,
    Section,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LineNumbering {
    count_by: u16,
    start: u16,
    restart: LineNumberRestart,
    distance: Option<Twips>,
}

impl LineNumbering {
    pub(crate) const fn from_validated(
        count_by: u16,
        start: u16,
        restart: LineNumberRestart,
        distance: Option<Twips>,
    ) -> Self {
        Self {
            count_by,
            start,
            restart,
            distance,
        }
    }

    pub(crate) const fn count_by(self) -> u16 {
        self.count_by
    }

    pub(crate) const fn start(self) -> u16 {
        self.start
    }

    pub(crate) const fn restart(self) -> LineNumberRestart {
        self.restart
    }

    pub(crate) const fn distance(self) -> Option<Twips> {
        self.distance
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SectionBreakKind {
    NextPage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PageProperties {
    size: PageSize,
    margins: PageMargins,
    mirror_margins: Option<bool>,
}

impl PageProperties {
    pub(crate) const fn new(
        size: PageSize,
        margins: PageMargins,
        mirror_margins: Option<bool>,
    ) -> Self {
        Self {
            size,
            margins,
            mirror_margins,
        }
    }

    pub(crate) const fn size(self) -> PageSize {
        self.size
    }

    pub(crate) const fn margins(self) -> PageMargins {
        self.margins
    }

    pub(crate) const fn mirror_margins(self) -> Option<bool> {
        self.mirror_margins
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PageOrientation {
    Portrait,
    Landscape,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PageSize {
    width: Twips,
    height: Twips,
    orientation: Option<PageOrientation>,
}

impl PageSize {
    pub(crate) const fn new(
        width: Twips,
        height: Twips,
        orientation: Option<PageOrientation>,
    ) -> Self {
        Self {
            width,
            height,
            orientation,
        }
    }

    pub(crate) const fn width(self) -> Twips {
        self.width
    }

    pub(crate) const fn height(self) -> Twips {
        self.height
    }

    pub(crate) const fn orientation(self) -> Option<PageOrientation> {
        self.orientation
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PageMargins {
    top: Twips,
    right: Twips,
    bottom: Twips,
    left: Twips,
    header: Twips,
    footer: Twips,
    gutter: Twips,
}

impl PageMargins {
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

    pub(crate) const fn top(self) -> Twips {
        self.top
    }

    pub(crate) const fn right(self) -> Twips {
        self.right
    }

    pub(crate) const fn bottom(self) -> Twips {
        self.bottom
    }

    pub(crate) const fn left(self) -> Twips {
        self.left
    }

    pub(crate) const fn header(self) -> Twips {
        self.header
    }

    pub(crate) const fn footer(self) -> Twips {
        self.footer
    }

    pub(crate) const fn gutter(self) -> Twips {
        self.gutter
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SectionColumns {
    count: u16,
    spacing: Option<Twips>,
    separator: Option<bool>,
}

impl SectionColumns {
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

    pub(crate) const fn count(self) -> u16 {
        self.count
    }

    pub(crate) const fn spacing(self) -> Option<Twips> {
        self.spacing
    }

    pub(crate) const fn separator(self) -> Option<bool> {
        self.separator
    }
}
