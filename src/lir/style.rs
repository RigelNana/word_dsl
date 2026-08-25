/// The built-in paragraph styles required by a compiled document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordStyles {
    includes_headings: bool,
}

impl WordStyles {
    pub(crate) const fn with_headings() -> Self {
        Self {
            includes_headings: true,
        }
    }

    pub(crate) const fn includes_headings(self) -> bool {
        self.includes_headings
    }
}
