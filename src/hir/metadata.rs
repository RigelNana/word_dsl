use crate::source::{SourceSpan, TextProvenance};

use super::{Length, TextFragment};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PunctuationCompression {
    None,
    Compress,
    CompressAndKana,
}

pub(crate) struct DocumentSettings {
    punctuation_compression: Option<PunctuationCompression>,
    punctuation_kerning: Option<bool>,
    east_asia_layout: Option<bool>,
    default_tab_stop: Option<Length>,
    latin_language: Option<LanguageTag>,
    east_asia_language: Option<LanguageTag>,
    origin: SourceSpan,
}

impl DocumentSettings {
    pub(crate) const fn new(
        punctuation_compression: Option<PunctuationCompression>,
        punctuation_kerning: Option<bool>,
        east_asia_layout: Option<bool>,
        default_tab_stop: Option<Length>,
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
        Option<PunctuationCompression>,
        Option<bool>,
        Option<bool>,
        Option<Length>,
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
