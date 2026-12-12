use crate::math::{MathAlignment, MathBreakBinary, MathBreakBinarySub, MathLimitLocation};
use crate::source::{SourceSpan, TextProvenance};

use super::Twips;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordMathSettings {
    pub(crate) font: Option<PropertyText>,
    pub(crate) break_binary: Option<MathBreakBinary>,
    pub(crate) break_binary_sub: Option<MathBreakBinarySub>,
    pub(crate) small_frac: Option<bool>,
    pub(crate) display_defaults: Option<bool>,
    pub(crate) left_margin: Option<Twips>,
    pub(crate) right_margin: Option<Twips>,
    pub(crate) default_alignment: Option<MathAlignment>,
    pub(crate) wrap_indent: Option<Twips>,
    pub(crate) integral_limits: Option<MathLimitLocation>,
    pub(crate) nary_limits: Option<MathLimitLocation>,
}

impl WordMathSettings {
    pub(crate) fn word_default() -> Self {
        Self {
            font: None,
            break_binary: Some(MathBreakBinary::Before),
            break_binary_sub: Some(MathBreakBinarySub::MinusMinus),
            small_frac: Some(false),
            display_defaults: Some(true),
            left_margin: Some(Twips::from_rounded(0)),
            right_margin: Some(Twips::from_rounded(0)),
            default_alignment: Some(MathAlignment::CenterGroup),
            wrap_indent: Some(Twips::from_rounded(1440)),
            integral_limits: Some(MathLimitLocation::SubSup),
            nary_limits: Some(MathLimitLocation::UnderOver),
        }
    }
}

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
    math: Option<WordMathSettings>,
    origin: SourceSpan,
}

impl WordDocumentSettings {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        punctuation_compression: Option<WordPunctuationCompression>,
        punctuation_kerning: Option<bool>,
        east_asia_layout: Option<bool>,
        default_tab_stop: Option<Twips>,
        latin_language: Option<LanguageTag>,
        east_asia_language: Option<LanguageTag>,
        math: Option<WordMathSettings>,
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

    pub(crate) fn ensure_default_math(&mut self) {
        if self.math.is_none() {
            self.math = Some(WordMathSettings::word_default());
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
        Option<WordMathSettings>,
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
