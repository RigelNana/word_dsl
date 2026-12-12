use super::{Text, Twips, WordMathSettings};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordPunctuationCompression {
    None,
    Compress,
    CompressAndKana,
}

pub(crate) struct WordSettingsParts {
    pub(crate) update_fields_on_open: bool,
    pub(crate) even_and_odd_headers: bool,
    pub(crate) punctuation_compression: Option<WordPunctuationCompression>,
    pub(crate) punctuation_kerning: Option<bool>,
    pub(crate) east_asia_layout: Option<bool>,
    pub(crate) default_tab_stop: Option<Twips>,
    pub(crate) latin_language: Option<Text>,
    pub(crate) east_asia_language: Option<Text>,
    pub(crate) math: Option<WordMathSettings>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordSettings {
    update_fields_on_open: bool,
    even_and_odd_headers: bool,
    punctuation_compression: Option<WordPunctuationCompression>,
    punctuation_kerning: Option<bool>,
    east_asia_layout: Option<bool>,
    default_tab_stop: Option<Twips>,
    latin_language: Option<Text>,
    east_asia_language: Option<Text>,
    math: Option<WordMathSettings>,
}

impl WordSettings {
    pub(crate) fn new(parts: WordSettingsParts) -> Self {
        Self {
            update_fields_on_open: parts.update_fields_on_open,
            even_and_odd_headers: parts.even_and_odd_headers,
            punctuation_compression: parts.punctuation_compression,
            punctuation_kerning: parts.punctuation_kerning,
            east_asia_layout: parts.east_asia_layout,
            default_tab_stop: parts.default_tab_stop,
            latin_language: parts.latin_language,
            east_asia_language: parts.east_asia_language,
            math: parts.math,
        }
    }

    pub(crate) const fn updates_fields_on_open(&self) -> bool {
        self.update_fields_on_open
    }

    pub(crate) const fn uses_even_and_odd_headers(&self) -> bool {
        self.even_and_odd_headers
    }

    pub(crate) const fn punctuation_compression(&self) -> Option<WordPunctuationCompression> {
        self.punctuation_compression
    }

    pub(crate) const fn punctuation_kerning(&self) -> Option<bool> {
        self.punctuation_kerning
    }

    pub(crate) const fn east_asia_layout(&self) -> Option<bool> {
        self.east_asia_layout
    }

    pub(crate) const fn default_tab_stop(&self) -> Option<Twips> {
        self.default_tab_stop
    }

    pub(crate) const fn latin_language(&self) -> Option<&Text> {
        self.latin_language.as_ref()
    }

    pub(crate) const fn east_asia_language(&self) -> Option<&Text> {
        self.east_asia_language.as_ref()
    }

    pub(crate) const fn math(&self) -> Option<&WordMathSettings> {
        self.math.as_ref()
    }
}
