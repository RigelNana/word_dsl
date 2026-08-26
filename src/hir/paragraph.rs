use super::{Length, ParagraphAlignment};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphFormat {
    alignment: Option<ParagraphAlignment>,
    indentation: ParagraphIndentation,
    spacing: ParagraphSpacing,
    pagination: ParagraphPagination,
    tabs: Vec<TabStop>,
}

pub(crate) type ParagraphFormatParts = (
    Option<ParagraphAlignment>,
    ParagraphIndentation,
    ParagraphSpacing,
    ParagraphPagination,
    Vec<TabStop>,
);

impl ParagraphFormat {
    pub(crate) const fn new(
        alignment: Option<ParagraphAlignment>,
        indentation: ParagraphIndentation,
        spacing: ParagraphSpacing,
        pagination: ParagraphPagination,
        tabs: Vec<TabStop>,
    ) -> Self {
        Self {
            alignment,
            indentation,
            spacing,
            pagination,
            tabs,
        }
    }

    pub(crate) fn into_parts(self) -> ParagraphFormatParts {
        (
            self.alignment,
            self.indentation,
            self.spacing,
            self.pagination,
            self.tabs,
        )
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.alignment.is_none()
            && self.indentation.start.is_none()
            && self.indentation.end.is_none()
            && self.indentation.first_line.is_none()
            && self.indentation.hanging.is_none()
            && self.spacing.before.is_none()
            && self.spacing.after.is_none()
            && self.spacing.line.is_none()
            && self.pagination.is_empty()
            && self.tabs.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphPagination {
    keep_with_next: Option<bool>,
    keep_together: Option<bool>,
    widow_control: Option<bool>,
    page_break_before: Option<bool>,
}

impl ParagraphPagination {
    pub(crate) const fn from_validated(
        keep_with_next: Option<bool>,
        keep_together: Option<bool>,
        widow_control: Option<bool>,
        page_break_before: Option<bool>,
    ) -> Self {
        Self {
            keep_with_next,
            keep_together,
            widow_control,
            page_break_before,
        }
    }

    pub(crate) const fn into_parts(
        self,
    ) -> (Option<bool>, Option<bool>, Option<bool>, Option<bool>) {
        (
            self.keep_with_next,
            self.keep_together,
            self.widow_control,
            self.page_break_before,
        )
    }

    const fn is_empty(self) -> bool {
        self.keep_with_next.is_none()
            && self.keep_together.is_none()
            && self.widow_control.is_none()
            && self.page_break_before.is_none()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphIndentation {
    start: Option<Length>,
    end: Option<Length>,
    first_line: Option<Length>,
    hanging: Option<Length>,
}

impl ParagraphIndentation {
    pub(crate) const fn from_validated(
        start: Option<Length>,
        end: Option<Length>,
        first_line: Option<Length>,
        hanging: Option<Length>,
    ) -> Self {
        Self {
            start,
            end,
            first_line,
            hanging,
        }
    }

    pub(crate) const fn into_parts(
        self,
    ) -> (
        Option<Length>,
        Option<Length>,
        Option<Length>,
        Option<Length>,
    ) {
        (self.start, self.end, self.first_line, self.hanging)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ParagraphSpacing {
    before: Option<Length>,
    after: Option<Length>,
    line: Option<LineSpacing>,
}

impl ParagraphSpacing {
    pub(crate) const fn from_validated(
        before: Option<Length>,
        after: Option<Length>,
        line: Option<LineSpacing>,
    ) -> Self {
        Self {
            before,
            after,
            line,
        }
    }

    pub(crate) const fn into_parts(self) -> (Option<Length>, Option<Length>, Option<LineSpacing>) {
        (self.before, self.after, self.line)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LineSpacing {
    Multiple { numerator: u128, denominator: u128 },
    Exact(Length),
    AtLeast(Length),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TabStop {
    position: Length,
    alignment: TabAlignment,
    leader: TabLeader,
}

impl TabStop {
    pub(crate) const fn from_validated(
        position: Length,
        alignment: TabAlignment,
        leader: TabLeader,
    ) -> Self {
        Self {
            position,
            alignment,
            leader,
        }
    }

    pub(crate) const fn into_parts(self) -> (Length, TabAlignment, TabLeader) {
        (self.position, self.alignment, self.leader)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TabAlignment {
    Start,
    Center,
    End,
    Decimal,
    Bar,
    Clear,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TabLeader {
    None,
    Dot,
    Hyphen,
    Underscore,
    Heavy,
    MiddleDot,
}
