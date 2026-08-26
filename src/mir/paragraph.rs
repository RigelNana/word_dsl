use super::{Twips, WordParagraphAlignment};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphFormat {
    alignment: Option<WordParagraphAlignment>,
    indentation: WordParagraphIndentation,
    spacing: WordParagraphSpacing,
    pagination: WordParagraphPagination,
    tabs: Vec<WordTabStop>,
}

pub(crate) type WordParagraphFormatParts = (
    Option<WordParagraphAlignment>,
    WordParagraphIndentation,
    WordParagraphSpacing,
    WordParagraphPagination,
    Vec<WordTabStop>,
);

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
            indentation: WordParagraphIndentation::new(None, None, None, None),
            spacing: WordParagraphSpacing::new(None, None, None),
            pagination: WordParagraphPagination::new(None, None, None, None),
            tabs: Vec::new(),
        }
    }

    pub(crate) const fn heading() -> Self {
        Self {
            alignment: None,
            indentation: WordParagraphIndentation::new(None, None, None, None),
            spacing: WordParagraphSpacing::new(None, None, None),
            pagination: WordParagraphPagination::new(Some(true), Some(true), None, None),
            tabs: Vec::new(),
        }
    }

    pub(crate) fn into_parts(self) -> WordParagraphFormatParts {
        (
            self.alignment,
            self.indentation,
            self.spacing,
            self.pagination,
            self.tabs,
        )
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
    pub(crate) const fn new(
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
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphIndentation {
    start: Option<Twips>,
    end: Option<Twips>,
    first_line: Option<Twips>,
    hanging: Option<Twips>,
}

impl WordParagraphIndentation {
    pub(crate) const fn new(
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

    pub(crate) const fn into_parts(
        self,
    ) -> (Option<Twips>, Option<Twips>, Option<Twips>, Option<Twips>) {
        (self.start, self.end, self.first_line, self.hanging)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WordParagraphSpacing {
    before: Option<Twips>,
    after: Option<Twips>,
    line: Option<WordLineSpacing>,
}

impl WordParagraphSpacing {
    pub(crate) const fn new(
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

    pub(crate) const fn into_parts(
        self,
    ) -> (Option<Twips>, Option<Twips>, Option<WordLineSpacing>) {
        (self.before, self.after, self.line)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordLineSpacing {
    Multiple(u32),
    Exact(Twips),
    AtLeast(Twips),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordTabStop {
    position: Twips,
    alignment: WordTabAlignment,
    leader: WordTabLeader,
}

impl WordTabStop {
    pub(crate) const fn new(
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

    pub(crate) const fn into_parts(self) -> (Twips, WordTabAlignment, WordTabLeader) {
        (self.position, self.alignment, self.leader)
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
