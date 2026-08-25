use crate::source::{SourceSpan, TextProvenance};

use super::TextFragment;

pub(crate) struct Metadata {
    title: Option<TextFragment>,
    authors: Vec<TextFragment>,
    language: Option<LanguageTag>,
    origin: SourceSpan,
}

impl Metadata {
    pub(crate) const fn new(
        title: Option<TextFragment>,
        authors: Vec<TextFragment>,
        language: Option<LanguageTag>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            title,
            authors,
            language,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Option<TextFragment>,
        Vec<TextFragment>,
        Option<LanguageTag>,
        SourceSpan,
    ) {
        (self.title, self.authors, self.language, self.origin)
    }
}

pub(crate) struct LanguageTag {
    value: TextFragment,
}

impl LanguageTag {
    pub(crate) const fn from_validated(
        value: String,
        provenance: TextProvenance,
        origin: Option<SourceSpan>,
    ) -> Self {
        Self {
            value: TextFragment::new(value, provenance, origin),
        }
    }

    pub(crate) fn into_value(self) -> TextFragment {
        self.value
    }
}
