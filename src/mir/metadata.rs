use crate::source::{SourceSpan, TextProvenance};

use super::Twips;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordPunctuationCompression {
    None,
    Compress,
    CompressAndKana,
}

pub(crate) struct WordDocumentSettings {
    punctuation_compression: Option<WordPunctuationCompression>,
    punctuation_kerning: Option<bool>,
    east_asia_layout: Option<bool>,
    default_tab_stop: Option<Twips>,
    latin_language: Option<LanguageTag>,
    east_asia_language: Option<LanguageTag>,
    origin: SourceSpan,
}

impl WordDocumentSettings {
    pub(crate) const fn new(
        punctuation_compression: Option<WordPunctuationCompression>,
        punctuation_kerning: Option<bool>,
        east_asia_layout: Option<bool>,
        default_tab_stop: Option<Twips>,
        latin_language: Option<LanguageTag>,
        east_asia_language: Option<LanguageTag>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            punctuation_compression,
            punctuation_kerning,
            east_asia_layout,
            default_tab_stop,
            latin_language,
            east_asia_language,
            origin,
        }
    }

    #[allow(clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
        Option<WordPunctuationCompression>,
        Option<bool>,
        Option<bool>,
        Option<Twips>,
        Option<LanguageTag>,
        Option<LanguageTag>,
        SourceSpan,
    ) {
        (
            self.punctuation_compression,
            self.punctuation_kerning,
            self.east_asia_layout,
            self.default_tab_stop,
            self.latin_language,
            self.east_asia_language,
            self.origin,
        )
    }
}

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
