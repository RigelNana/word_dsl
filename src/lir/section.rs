use super::Twips;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SectionProperties {
    page: Option<PageProperties>,
    columns: Option<SectionColumns>,
    break_kind: Option<SectionBreakKind>,
}

impl SectionProperties {
    pub(crate) const fn new(
        page: Option<PageProperties>,
        columns: Option<SectionColumns>,
        break_kind: Option<SectionBreakKind>,
    ) -> Self {
        Self {
            page,
            columns,
            break_kind,
        }
    }

    pub(crate) const fn page(self) -> Option<PageProperties> {
        self.page
    }

    pub(crate) const fn columns(self) -> Option<SectionColumns> {
        self.columns
    }

    pub(crate) const fn break_kind(self) -> Option<SectionBreakKind> {
        self.break_kind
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
}

impl PageProperties {
    pub(crate) const fn new(size: PageSize, margins: PageMargins) -> Self {
        Self { size, margins }
    }

    pub(crate) const fn size(self) -> PageSize {
        self.size
    }

    pub(crate) const fn margins(self) -> PageMargins {
        self.margins
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PageSize {
    width: Twips,
    height: Twips,
}

impl PageSize {
    pub(crate) const fn new(width: Twips, height: Twips) -> Self {
        Self { width, height }
    }

    pub(crate) const fn width(self) -> Twips {
        self.width
    }

    pub(crate) const fn height(self) -> Twips {
        self.height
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
pub(crate) struct SectionColumns(u16);

impl SectionColumns {
    pub(crate) const fn from_validated(count: u16) -> Self {
        Self(count)
    }

    pub(crate) const fn count(self) -> u16 {
        self.0
    }
}
