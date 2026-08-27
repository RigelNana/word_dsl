use crate::source::{SourceSpan, TextProvenance};

pub(crate) struct CorePropertiesPlan {
    title: Option<PropertyText>,
    authors: Vec<PropertyText>,
    language: Option<LanguageTag>,
    origin: SourceSpan,
}

impl CorePropertiesPlan {
    pub(crate) const fn new(
        title: Option<PropertyText>,
        authors: Vec<PropertyText>,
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
        Option<PropertyText>,
        Vec<PropertyText>,
        Option<LanguageTag>,
        SourceSpan,
    ) {
        (self.title, self.authors, self.language, self.origin)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PropertyText {
    text: String,
    provenance: TextProvenance,
    origin: Option<SourceSpan>,
}

impl PropertyText {
    pub(crate) const fn new(
        text: String,
        provenance: TextProvenance,
        origin: Option<SourceSpan>,
    ) -> Self {
        Self {
            text,
            provenance,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (String, TextProvenance, Option<SourceSpan>) {
        (self.text, self.provenance, self.origin)
    }
}

pub(crate) struct LanguageTag {
    value: PropertyText,
}

impl LanguageTag {
    pub(crate) const fn from_validated(value: PropertyText) -> Self {
        Self { value }
    }

    pub(crate) fn into_value(self) -> PropertyText {
        self.value
    }
}
