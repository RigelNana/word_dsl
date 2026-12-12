use crate::math::{MathAlignment, MathBreakBinary, MathBreakBinarySub, MathLimitLocation};
use crate::source::{SourceSpan, TextProvenance};

use super::{Length, TextFragment};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct MathSettings {
    pub(crate) font: Option<TextFragment>,
    pub(crate) break_binary: Option<MathBreakBinary>,
    pub(crate) break_binary_sub: Option<MathBreakBinarySub>,
    pub(crate) small_frac: Option<bool>,
    pub(crate) display_defaults: Option<bool>,
    pub(crate) left_margin: Option<Length>,
    pub(crate) right_margin: Option<Length>,
    pub(crate) default_alignment: Option<MathAlignment>,
    pub(crate) wrap_indent: Option<Length>,
    pub(crate) integral_limits: Option<MathLimitLocation>,
    pub(crate) nary_limits: Option<MathLimitLocation>,
}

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
    math: Option<MathSettings>,
    origin: SourceSpan,
}

impl DocumentSettings {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        punctuation_compression: Option<PunctuationCompression>,
        punctuation_kerning: Option<bool>,
        east_asia_layout: Option<bool>,
        default_tab_stop: Option<Length>,
        latin_language: Option<LanguageTag>,
        east_asia_language: Option<LanguageTag>,
        math: Option<MathSettings>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            punctuation_compression,
            punctuation_kerning,
            east_asia_layout,
            default_tab_stop,
            latin_language,
            east_asia_language,
            math,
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
        Option<MathSettings>,
        SourceSpan,
    ) {
        (
            self.punctuation_compression,
            self.punctuation_kerning,
            self.east_asia_layout,
            self.default_tab_stop,
            self.latin_language,
            self.east_asia_language,
            self.math,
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
