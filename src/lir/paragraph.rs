use super::{Twips, WordParagraphAlignment};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphFormat {
    alignment: Option<WordParagraphAlignment>,
    indentation: WordParagraphIndentation,
    spacing: WordParagraphSpacing,
    pagination: WordParagraphPagination,
    tabs: Vec<WordTabStop>,
}

impl WordParagraphFormat {
    pub(crate) const fn new(
        alignment: Option<WordParagraphAlignment>,
        indentation: WordParagraphIndentation,
        spacing: WordParagraphSpacing,
        pagination: WordParagraphPagination,
        tabs: Vec<WordTabStop>,
    ) -> Self {
        Self {
            alignment,
            indentation,
            spacing,
            pagination,
            tabs,
        }
    }

    pub(crate) const fn empty() -> Self {
        Self {
            alignment: None,
            indentation: WordParagraphIndentation::from_validated(None, None, None, None),
            spacing: WordParagraphSpacing::from_validated(None, None, None),
            pagination: WordParagraphPagination::from_validated(None, None, None, None),
            tabs: Vec::new(),
        }
    }

    pub(crate) const fn alignment(&self) -> Option<WordParagraphAlignment> {
        self.alignment
    }

    pub(crate) const fn indentation(&self) -> WordParagraphIndentation {
        self.indentation
    }

    pub(crate) const fn spacing(&self) -> WordParagraphSpacing {
        self.spacing
    }

    pub(crate) const fn keeps_with_next(&self) -> Option<bool> {
        self.pagination.keep_with_next
    }

    pub(crate) const fn keeps_together(&self) -> Option<bool> {
        self.pagination.keep_together
    }

    pub(crate) const fn widow_control(&self) -> Option<bool> {
        self.pagination.widow_control
    }

    pub(crate) const fn page_break_before(&self) -> Option<bool> {
        self.pagination.page_break_before
    }

    pub(crate) fn tabs(&self) -> &[WordTabStop] {
        &self.tabs
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.alignment.is_none()
            && self.indentation.is_empty()
            && self.spacing.is_empty()
            && self.pagination.is_empty()
            && self.tabs.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphPagination {
    keep_with_next: Option<bool>,
    keep_together: Option<bool>,
    widow_control: Option<bool>,
    page_break_before: Option<bool>,
}

impl WordParagraphPagination {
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

    const fn is_empty(self) -> bool {
        self.keep_with_next.is_none()
            && self.keep_together.is_none()
            && self.widow_control.is_none()
            && self.page_break_before.is_none()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphIndentation {
    start: Option<Twips>,
    end: Option<Twips>,
    first_line: Option<Twips>,
    hanging: Option<Twips>,
}

impl WordParagraphIndentation {
    pub(crate) const fn from_validated(
        start: Option<Twips>,
        end: Option<Twips>,
        first_line: Option<Twips>,
        hanging: Option<Twips>,
    ) -> Self {
        Self {
            start,
            end,
            first_line,
            hanging,
        }
    }

    pub(crate) const fn start(self) -> Option<Twips> {
        self.start
    }

    pub(crate) const fn end(self) -> Option<Twips> {
        self.end
    }

    pub(crate) const fn first_line(self) -> Option<Twips> {
        self.first_line
    }

    pub(crate) const fn hanging(self) -> Option<Twips> {
        self.hanging
    }

    const fn is_empty(self) -> bool {
        self.start.is_none()
            && self.end.is_none()
            && self.first_line.is_none()
            && self.hanging.is_none()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphSpacing {
    before: Option<Twips>,
    after: Option<Twips>,
    line: Option<WordLineSpacing>,
}

impl WordParagraphSpacing {
    pub(crate) const fn from_validated(
        before: Option<Twips>,
        after: Option<Twips>,
        line: Option<WordLineSpacing>,
    ) -> Self {
        Self {
            before,
            after,
            line,
        }
    }

    pub(crate) const fn before(self) -> Option<Twips> {
        self.before
    }

    pub(crate) const fn after(self) -> Option<Twips> {
        self.after
    }

    pub(crate) const fn line(self) -> Option<WordLineSpacing> {
        self.line
    }

    const fn is_empty(self) -> bool {
        self.before.is_none() && self.after.is_none() && self.line.is_none()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordLineSpacing {
    Multiple(u32),
    Exact(Twips),
    AtLeast(Twips),
}

impl WordLineSpacing {
    pub(crate) const fn value(self) -> u32 {
        match self {
            Self::Multiple(value) => value,
            Self::Exact(value) | Self::AtLeast(value) => value.value(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordTabStop {
    position: Twips,
    alignment: WordTabAlignment,
    leader: WordTabLeader,
}

impl WordTabStop {
    pub(crate) const fn from_validated(
        position: Twips,
        alignment: WordTabAlignment,
        leader: WordTabLeader,
    ) -> Self {
        Self {
            position,
            alignment,
            leader,
        }
    }

    pub(crate) const fn position(self) -> Twips {
        self.position
    }

    pub(crate) const fn alignment(self) -> WordTabAlignment {
        self.alignment
    }

    pub(crate) const fn leader(self) -> WordTabLeader {
        self.leader
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTabAlignment {
    Start,
    Center,
    End,
    Decimal,
    Bar,
    Clear,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordTabLeader {
    None,
    Dot,
    Hyphen,
    Underscore,
    Heavy,
    MiddleDot,
}
